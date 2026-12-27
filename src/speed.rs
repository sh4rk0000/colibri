//! `coli speed`: runs a program and says which of its lines take the time.
//!
//! The program is the one of `coli run`, with the same optimizations. The C code says the line that it
//! comes from (`#line`), and the C compiler writes these lines in its assembly language. There, we put a
//! label where the line changes, and a table of all the labels at the end: nothing else changes. While
//! the program runs, runtime/speed.c looks a thousand times per second at which line it is.

use crate::check::{Checker, Code, Ty};
use crate::gen::{walk, walk_expr, Node, LINE_NAME};
use crate::syntax::{Expr, Files, Kind};
use crate::{language, program_code, stop};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// The first lines of such a program. The code of the runtime has no lines of its own: when it goes
/// inside a function of the user, it belongs to the line that calls it.
pub const FRONT: &str = "#define SPEED 1\n";
const NO_LINES: &str = "#define static static __attribute__((nodebug))\n";
pub const OPTIONS: [&str; 3] = ["-gline-tables-only", "-gdwarf-4", "-fno-omit-frame-pointer"];

/// Like in runtime/speed.c.
const MOST: usize = 50000;
const HEAD: usize = 17 + CORES * 4;
const CORES: usize = 16;
const LINE: usize = 7;

pub fn prepare(runtime: &str) -> String {
    let ours = runtime.replacen("// `coli speed` puts runtime/speed.c here\n", include_str!("../runtime/speed.c"), 1);
    // a compiled program is kept: another way to write the table must give another program
    let mut h = DefaultHasher::new();
    include_str!("speed.rs").hash(&mut h);
    format!("{FRONT}// {:x}\n{NO_LINES}{ours}#undef static\n", h.finish())
}

/// The line of the user in the comment that follows a `.loc`, like
/// `coli-line:12:0 @[ coli-line:7:0 ]`: line 12 of a function that went inside line 7.
fn line_of(loc: &str) -> u64 {
    let name = format!("{LINE_NAME}:");
    let after = loc.split(&name).nth(1).map(|t| t.split(|c: char| !c.is_ascii_digit()).next().unwrap());
    after.and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Adds the table to a file in assembly language.
pub fn write_places(file: &Path) -> std::io::Result<()> {
    // some texts are not in UTF-8 there: one letter for each byte
    let text: String = std::fs::read(file)?.into_iter().map(|b| b as char).collect();
    let mac = text.contains("\n\t.section\t__TEXT,");
    let (label, name) = if mac { ("Lcoli", "_") } else { (".Lcoli", "") };
    let mut out = String::with_capacity(text.len() * 2);
    let (mut places, mut lines) = (String::new(), BTreeSet::new());
    let mut count = 0;
    let mut found = vec![];
    let (mut now, mut next) = (None, 0);
    let all: Vec<&str> = text.lines().collect();
    let block = |l: &str| l.starts_with("LBB") || l.starts_with(".LBB");
    // `.loc 1 0 5`: line 0, the compiler doesn't know. The line before goes on, in the C code of the modules too
    let is_line = |t: &str| t.starts_with(".loc\t") && (t.split_whitespace().nth(2) != Some("0") || line_of(t) > 0);
    for (i, &l) in all.iter().enumerate() {
        let t = l.trim_start();
        let ends = t.starts_with(".cfi_endproc") || t.starts_with(".seh_endproc");
        if is_line(t) {
            next = line_of(t);
        } else if block(l) {
            // The program jumps here, often at the start of a loop. When its first instructions say nothing,
            // they go with those after them, not with what comes before the loop.
            let own = all[i + 1..].iter().take_while(|l| !block(l) && !l.contains("_endproc")).map(|l| l.trim_start()).find(|t| is_line(t));
            next = own.map_or(next, line_of);
        }
        if ends {
            next = 0;
        }
        let code = l.starts_with('\t') && !t.starts_with(['.', '#', ';', '/', '@']);
        if (code || ends) && now != Some(next) {
            count += 1;
            let _ = writeln!(out, "{label}{count}:");
            found.push(next);
            lines.insert(next);
            now = Some(next);
        }
        out += l;
        out.push('\n');
        if ends {
            now = None;
        }
    }
    lines.remove(&0);
    let number: HashMap<u64, usize> = lines.iter().enumerate().map(|(i, l)| (*l, i + 1)).collect();
    for (i, line) in found.iter().enumerate() {
        let _ = writeln!(places, "\t.quad\t{label}{}\n\t.quad\t{}", i + 1, number.get(line).unwrap_or(&0));
    }
    let lines: String = lines.iter().map(|l| format!("\t.quad\t{l}\n")).collect();
    let data = if mac { ".section\t__DATA,__data" } else { ".data" };
    let end = |n: &str| format!("\t.globl\t{name}{n}\n{name}{n}:\n");
    out += &format!("\t{data}\n\t.p2align\t3\n{}{places}{}{}{lines}{}\t.quad\t0\n", end("speed_places"), end("speed_places_end"), end("speed_lines"), end("speed_lines_end"));
    // on a Mac, this one must stay the last
    let last = ".subsections_via_symbols\n";
    if out.contains(last) {
        out = out.replacen(last, "", 1) + last;
    }
    std::fs::write(file, out.chars().map(|c| c as u8).collect::<Vec<u8>>())
}

struct Line {
    code: u32,
    /// Like all the times here: 1000 for each millisecond.
    samples: u64,
    doing: [u64; 3],
    bytes: u64,
}

pub fn run(file: &str, args: &[String]) -> ! {
    let (c, files) = crate::load(file);
    let exe = crate::made(&program_code(&c, &files, false, true)).0;
    let numbers = std::env::temp_dir().join(format!("colibri-speed-{}", std::process::id()));
    let ready = std::fs::File::create(&numbers).and_then(|f| f.set_len(((HEAD + MOST * LINE) * 8) as u64));
    if let Err(e) = ready {
        stop(&format!("Error: can't write {} ({e})", numbers.display()));
    }
    let start = Instant::now();
    let child = Command::new(&exe).args(args).env("COLIBRI_SPEED", &numbers).spawn();
    let mut child = child.unwrap_or_else(|e| stop(&format!("Error: can't start the program ({e})")));
    let _job = crate::together::Together::new(&child);
    crate::watch::on_ctrl_c(); // it stops the program, and we still have something to say
    let status = child.wait();
    let took = start.elapsed();
    let bytes = std::fs::read(&numbers).unwrap_or_default();
    let _ = std::fs::remove_file(&numbers);
    let all: Vec<u64> = bytes.chunks_exact(8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).collect();
    if all.len() >= HEAD {
        std::eprint!("{}", report(&c, &files, &all, took));
        if std::env::var_os("COLIBRI_SPEED_CORES").is_some() {
            // for the tests of Colibri itself, on computers that nobody can visit
            for (i, n) in all[17..HEAD].chunks(4).enumerate().filter(|(_, n)| n.iter().any(|x| *x > 0)) {
                std::eprintln!("(thread {i}: looked at {} times, waiting {}, not readable {}, {} ms of work)", n[0], n[1], n[2], n[3] / 1000);
            }
            std::eprintln!("(all: {} ms, {} ms outside of the lines, {} ms for the system)", all[1] / 1000, all[2] / 1000, (f64::from_bits(all[16]) * 1000.0).round());
        }
    }
    std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1))
}

fn seconds(s: f64) -> String {
    if s < 1.0 { format!("{} ms", (s * 1000.0).round()) } else { format!("{s:.2} s") }
}
fn size(b: u64) -> String {
    language::say(&match b {
        0..=9_999_999 => format!("{} KB", b / 1000),
        10_000_000..=9_999_999_999 => format!("{} MB", b / 1_000_000),
        _ => format!("{} GB", b / 1_000_000_000),
    })
}
fn percent(part: u64, all: u64) -> u64 {
    (part * 100 + all / 2) / all.max(1)
}

fn report(c: &Checker, files: &Files, all: &[u64], took: Duration) -> String {
    let [count, samples, other, cleaning, cleaned, images] = [0, 1, 2, 3, 4, 5].map(|i| all[i]);
    let number = |i: usize| f64::from_bits(all[i]);
    let one = |i: usize| &all[HEAD + i * LINE..HEAD + (i + 1) * LINE];
    let lines: Vec<Line> = (0..(count as usize).min(MOST)).map(|i| one(i)).map(|l| Line { code: l[0] as u32, samples: l[1], doing: [l[2], l[3], l[4]], bytes: l[5] }).collect();
    let mut out = String::from("\n");
    let mut say = |t: &str| {
        out += &language::lines(t);
        out.push('\n');
    };
    let work = number(16);
    let name = &files.names[0];
    if samples < 20_000 {
        say(&format!("{name} ran for {}, and worked too little to say where its time goes.", seconds(took.as_secs_f64())));
        return out;
    }
    say(&format!("{name} ran for {}, with {} of work.", seconds(took.as_secs_f64()), seconds(work)));
    let place = |code: u32| {
        let (file, line) = ((code >> 20) as usize, code & 0xfffff);
        let text = files.texts[file].lines().nth(line as usize - 1).unwrap_or("").trim();
        let text: String = if text.chars().count() > 60 { text.chars().take(57).chain("...".chars()).collect() } else { text.into() };
        let line = language::say(&format!("line {line}"));
        (if file == 0 { line } else { format!("{}, {line}", files.names[file]) }, text)
    };
    // the biggest first, without those that are almost nothing
    let table = |value: &dyn Fn(&Line) -> u64, all: u64, shown: &dyn Fn(&Line) -> String| {
        let mut v: Vec<&Line> = lines.iter().filter(|l| value(l) * 100 >= all && value(l) > 0).collect();
        v.sort_by_key(|l| std::cmp::Reverse(value(l)));
        v.truncate(10);
        let places: Vec<_> = v.iter().map(|l| place(l.code)).collect();
        let wide = places.iter().map(|p| p.0.chars().count()).max().unwrap_or(0);
        let mut t = String::new();
        for (l, (place, text)) in v.iter().zip(places) {
            let _ = writeln!(t, "  {place:wide$} {:>4}%  {}  {text}", percent(value(l), all), shown(l));
        }
        t
    };
    let bar = |l: &Line| format!("{:10}", "█".repeat((percent(l.samples, samples) as usize).div_ceil(10)));
    let raw = |out: &mut String, t: &str| out.push_str(t);
    say("");
    raw(&mut out, &table(&|l| l.samples, samples, &bar));
    let mut say = |t: &str| {
        out += &language::lines(t);
        out.push('\n');
    };
    if percent(other, samples) > 0 {
        say(&format!("  {}% is around the program: its start, the system...", percent(other, samples)));
    }

    let owner = owners(c);
    let mut functions: HashMap<&str, u64> = HashMap::new();
    for l in &lines {
        *functions.entry(owner.get(&l.code).map_or("", |n| n)).or_default() += l.samples;
    }
    let mut functions: Vec<_> = functions.into_iter().filter(|f| f.1 * 100 >= samples).collect();
    functions.sort_by_key(|f| (std::cmp::Reverse(f.1), f.0));
    if functions.iter().any(|f| !f.0.is_empty()) {
        say("\nIn each function, without the functions that it calls:");
        for (n, s) in functions.iter().take(8) {
            let n = if n.is_empty() { "the main program" } else { n };
            let n = language::say(n);
            say(&format!("  {:>3}%  {n}", percent(*s, samples)));
        }
    }

    let made: u64 = lines.iter().map(|l| l.bytes).sum();
    if made > 10_000_000 {
        say(&format!("\nMemory: {} made. It was cleaned {cleaned} times, and that took {}% of the time.", size(made), percent(cleaning, samples)));
        let t = table(&|l| l.bytes, made, &|l| format!("{:>7}", size(l.bytes)));
        out += &t;
    }

    let mut say = |t: &str| {
        out += &language::lines(t);
        out.push('\n');
    };
    if images > 0 {
        say(&format!("\nImages: {images}, with {:.1} ms of work for each one. More than 16.7 ms is too slow for 60 per second.", number(6) * 1000.0 / images as f64));
        for i in 0..3 {
            let [time, n, code] = [0, 1, 2].map(|k| number(7 + i * 3 + k));
            if time > 0.0 {
                let time = format!("{:.1} ms", time * 1000.0);
                say(&if code > 0.0 { format!("  image {n}: {time}, most of it on {}", place(code as u32).0) } else { format!("  image {n}: {time}") });
            }
        }
    }
    if images > 0 && lines.iter().any(|l| percent(l.samples, samples) >= 10 && place(l.code).1.contains(".running(")) {
        say("All that the program draws is painted at the end of the image: that time is on the line with running().");
    }
    let advice: Vec<String> = lines.iter().filter(|l| l.samples >= 50_000 && percent(l.samples, samples) >= 15).filter_map(|l| Some(format!("  {}   {}\n", place(l.code).0, language::say(&advice(c, l)?)))).collect();
    if !advice.is_empty() {
        say("\nTo make it faster:");
        advice.iter().for_each(|a| out += a); // already translated
    }
    out
}

/// The function of each line.
fn owners(c: &Checker) -> HashMap<u32, String> {
    let mut all = HashMap::new();
    for inst in &c.insts {
        if let Code::Init = inst.code {
            let thing = &c.things[inst.thing.unwrap()].ast;
            thing.fields.iter().for_each(|f| drop(all.insert(f.1.code(), thing.name.clone())));
        }
        let Code::Func(f) = &inst.code else { continue };
        let thing = inst.thing.map_or(String::new(), |t| c.things[t].ast.name.clone() + ".");
        let name = format!("{thing}{}", f.name);
        all.insert(f.at.code(), name.clone());
        walk(&f.body, &mut |n| {
            let at = match n {
                Node::Stmt(s) => s.at,
                Node::Expr(e) => e.at,
            };
            all.insert(at.code(), name.clone());
        });
    }
    all
}

/// Only what is sure: more than half of the samples of this line were inside this very work.
fn advice(c: &Checker, l: &Line) -> Option<String> {
    let what = l.doing.iter().position(|n| *n * 2 > l.samples)?;
    let mut found = None;
    let program = c.program();
    let mut look = |types: &HashMap<u32, Ty>, n: Node| {
        let Node::Expr(e) = n else { return };
        if e.at.code() != l.code || found.is_some() {
            return;
        }
        let list = |x: &Expr| match (types.get(&x.id).map(|t| c.ty(t)), &x.kind) {
            (Some(Ty::List(of)), Kind::Name(n) | Kind::Field(_, n)) => Some((*of, n.clone())),
            _ => None,
        };
        found = match (&e.kind, what) {
            (Kind::In(_, x), 0) => list(x).filter(|(of, _)| matches!(of, Ty::Int | Ty::Text)).map(|(_, n)| {
                format!("`{n}` is a list, so `in` looks at its items one after the other. A map finds at once: {n}[x] = true to put x in it, then `x in {n}`")
            }),
            (Kind::Method(x, m, _), 0) if m == "find" || m == "remove" => list(x).map(|(_, n)| format!("`{m}` looks at the items of `{n}` one after the other, and this list is long")),
            (Kind::Method(x, m, _), 1) if m == "insert" || m == "remove_at" => {
                list(x).map(|(_, n)| format!("`{m}` moves all the items of `{n}` that come after. At the end of a list nothing has to move: `add` and `pop` are immediate"))
            }
            _ => None,
        };
    };
    for inst in &c.insts {
        let mut see = |n: Node| look(&inst.types, n);
        match &inst.code {
            Code::Main => walk(&program.main, &mut |n| see(n)),
            Code::Func(f) => walk(&f.body, &mut |n| see(n)),
            Code::Init => c.things[inst.thing.unwrap()].ast.fields.iter().for_each(|f| walk_expr(&f.2, &mut |n| see(n))),
        }
    }
    if what == 2 {
        found = Some("a long text is copied again each time. Put the parts in a list, then join them once: parts.join(\"\")".into());
    }
    found
}
