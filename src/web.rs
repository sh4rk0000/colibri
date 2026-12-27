//! What is special in the C code for a web page. runtime/colibri.c explains why: a program there
//! can't wait, and nobody can read the local variables of its functions.
//!
//! gen.rs leaves marks in the C code, each on its own line:
//!   @function      a function starts (the line before has its name)
//!   @def t5        the C variable t5 has a new value, that is a pointer
//!   @loop, @end    around a loop
//!   @poll          a good place to clean the memory
//! `finish` replaces them. The memory is cleaned only in the loops, and in the functions that call
//! themselves, when they use new memory. A pointer goes in `held`, where the cleaner sees it, when it
//! is used again after such a place.

use crate::check::{Checker, Code};
use crate::gen::{walk, walk_expr, Node};
use crate::syntax::{Do, Expr, Kind, Pos, Stmt};
use std::collections::{HashMap, HashSet};

pub const TRIES: &str = "#define TRIES 1\n";
/// Makes a thing for a C function, that can't be left in the middle.
pub const FRESH: &str = "no_clean++, no_pause++; void *p = fnN(); no_clean--, no_pause--; return p;";
/// The page calls this one until the program ends.
pub const START: &str = "
FOR_PAGE(turn) void page_turn(void) {
    waking = pausing;
    if (!pausing) {
        rt_init(0, NULL, __builtin_frame_address(0));
        file_names = all_files;
        root_start = &G;
        root_words = sizeof G / sizeof(void *);
    }
    pausing = 0;
    pause_top = pause_room;
    program();
    if (pausing) return;
    before_exit();
    exit(0);
}
";
/// The functions in C that can wait.
pub const WAIT: [&str; 2] = ["_game_running", "_web_run"];

fn waits_here(e: &Expr) -> bool {
    matches!(&e.kind, Kind::Call(n, _) if n == "ask" || n == "wait" || WAIT.contains(&n.as_str()))
}
/// The inside of a loop that does nothing.
pub fn idle(b: &[Stmt]) -> bool {
    b.iter().all(|s| matches!(s.kind, Do::Pass))
}
fn is_idle(s: &Stmt) -> bool {
    matches!(&s.kind, Do::While(_, b) | Do::Repeat(None, b) if idle(b))
}
/// Shows `f` the lines and values of a function, without those that it calls.
fn look(c: &Checker, i: usize, mut look: impl FnMut(Node)) {
    let inst = &c.insts[i];
    match &inst.code {
        Code::Main => walk(&c.program().main, &mut look),
        Code::Func(g) => walk(&g.body, &mut look),
        Code::Init => c.things[inst.thing.unwrap()].ast.fields.iter().for_each(|x| walk_expr(&x.2, &mut look)),
    }
}
/// The functions with such a value. (A function of the program can also be called `ask`.)
fn functions(c: &Checker, line: impl Fn(&Stmt) -> bool, f: impl Fn(&Expr) -> bool) -> HashSet<usize> {
    let has = |i: &usize| {
        let mut yes = false;
        look(c, *i, |n| {
            yes |= match n {
                Node::Stmt(s) => line(s),
                Node::Expr(e) => c.insts[*i].called(e.id).next().is_none() && f(e),
            }
        });
        yes
    };
    (0..c.insts.len()).filter(has).collect()
}
fn callers(c: &Checker, found: &HashSet<usize>) -> HashSet<usize> {
    (0..c.insts.len()).filter(|i| found.contains(i) || !c.reach(*i).is_disjoint(found)).collect()
}
/// The functions that can wait.
pub fn pausing(c: &Checker) -> HashSet<usize> {
    callers(c, &functions(c, is_idle, waits_here))
}
/// Can this line of the function `inst` wait?
pub fn waits(c: &Checker, pausing: &HashSet<usize>, inst: usize, s: &Stmt) -> bool {
    let mut yes = false;
    walk(std::slice::from_ref(s), &mut |n| {
        yes |= matches!(n, Node::Stmt(s) if is_idle(s));
        if let Node::Expr(e) = n {
            let mut called = c.insts[inst].called(e.id).peekable();
            yes |= if called.peek().is_none() { waits_here(e) } else { called.any(|i| pausing.contains(&i)) };
        }
    });
    yes
}

/// Where the program does something that can't work in a web page: a connection, or a site.
pub fn cannot(c: &Checker) -> Option<Pos> {
    let no = |n: &str| ["_net_", "_udp_", "_site_"].iter().any(|s| n.starts_with(s));
    let bad = callers(c, &functions(c, |_| false, |e| matches!(&e.kind, Kind::Call(n, _) if no(n))));
    let ours = |file: u32| !c.program().included[file as usize];
    let mut at = None;
    for i in 0..c.insts.len() {
        look(c, i, |n| {
            let Node::Expr(e) = n else { return };
            for called in c.insts[i].called(e.id) {
                let theirs = matches!(&c.insts[called].code, Code::Func(f) if !ours(f.at.file));
                if at.is_none() && ours(e.at.file) && theirs && bad.contains(&called) {
                    at = Some(e.at);
                }
            }
        });
    }
    at
}

struct Function<'a> {
    name: &'a str,
    lines: Vec<&'a str>,
    /// For each line, the functions that it calls, and whether it uses new memory.
    calls: Vec<Vec<&'a str>>,
    fresh: Vec<bool>,
    loops: Vec<(usize, usize)>,
}

/// The names in a line, and where they are.
fn words(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let words = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty());
    words.map(move |w| (w.as_ptr() as usize - line.as_ptr() as usize, w))
}
/// The functions of the runtime that never make anything. The others are supposed to.
fn is_quiet(f: &str) -> bool {
    const NAMES: &str = " if for while switch return sizeof offsetof INT64_C KEEP OWN STACK_CHECK pause_frame TRY TRY_SET TRY_BACK \
        fail fail_big fail_own fail_text fabs floor ceil round sqrt sin cos tan asin acos atan atan2 exp pow to_whole now_seconds random_dec random_int \
        t_len t_eq t_cmp t_cmp_letter t_at_cmp t_is t_in memchr t_has t_starts t_ends t_find t_from_bool slot_eq map_at map_look map_remove map_clear sort_by sort_with memcmp fn_eq game_need \
        game_clear game_rect game_circle game_line game_text game_text_width game_pixels game_clip game_key game_mouse game_button game_wheel \
        game_writing game_pad game_stick game_has_pad game_has_card game_size game_caller game_beep ";
    const STARTS: [&str; 9] = ["i_", "f_", "sum_", "min_", "max_", "sort_", "out_", "range_count_", "__"];
    const LISTS: [&str; 8] = ["at", "pop", "remove", "remove_at", "reverse", "shuffle", "pick", "find"];
    NAMES.contains(&format!(" {f} "))
        || STARTS.iter().any(|s| f.starts_with(s))
        || ["lI_", "lF_", "lB_", "lP_"].iter().any(|s| f.strip_prefix(s).is_some_and(|r| LISTS.contains(&r)))
}
fn is_function(w: &str) -> bool {
    w.strip_prefix("fn").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'_'))
}

fn read<'a>(name: &'a str, text: &'a str) -> Function<'a> {
    let lines: Vec<&str> = text.lines().collect();
    let (mut calls, mut fresh, mut loops, mut open) = (vec![], vec![], vec![], vec![]);
    for (i, l) in lines.iter().enumerate() {
        match *l {
            "@loop" => open.push(i),
            "@end" => loops.push((open.pop().unwrap(), i)),
            _ => {}
        }
        let (mut called, mut new) = (vec![], false);
        // a function that follows starts with its name, or with the shape of its frame
        if !["@", "static ", "INLINE ", "struct Frame", "struct Seen"].iter().any(|s| l.starts_with(s)) {
            for (at, w) in words(l) {
                if !l[at + w.len()..].starts_with('(') {
                    continue;
                }
                if is_function(w) {
                    called.push(w);
                } else {
                    new |= !is_quiet(w);
                }
            }
        }
        calls.push(called);
        fresh.push(new);
    }
    Function { name, lines, calls, fresh, loops }
}

/// All the functions that do something, or that call one of them.
fn spread<'a>(all: &[Function<'a>], mut found: HashSet<&'a str>) -> HashSet<&'a str> {
    loop {
        let before = found.len();
        for f in all {
            if f.calls.iter().flatten().any(|c| found.contains(c)) {
                found.insert(f.name);
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

/// Replaces the marks of all the functions.
pub fn finish(code: &str) -> String {
    let mut parts = code.split("@function\n");
    let mut head = parts.next().unwrap();
    let mut out = head.to_string();
    let mut all = vec![];
    for text in parts {
        let line = head.trim_end().lines().last().unwrap();
        let name = words(line).map(|w| w.1).find(|w| is_function(w) || *w == "program" || w.starts_with("turns")).unwrap();
        all.push(read(name, text));
        head = text;
    }
    let fresh = spread(&all, all.iter().filter(|f| f.fresh.contains(&true)).map(|f| f.name).collect());
    // the places where the memory is really cleaned: in a loop that uses new memory
    let polls: Vec<Vec<usize>> = all
        .iter()
        .map(|f| {
            let uses = |a: usize, b: usize| (a..b).any(|i| f.fresh[i] || f.calls[i].iter().any(|c| fresh.contains(c)));
            let around = |i: usize| f.loops.iter().filter(|l| l.0 < i && i < l.1).max_by_key(|l| l.0).copied().unwrap_or((0, f.lines.len()));
            (0..f.lines.len()).filter(|i| f.lines[*i] == "@poll" && uses(around(*i).0, around(*i).1)).collect()
        })
        .collect();
    let cleaned = |f: &Function, i: usize| f.fresh[i] && f.lines[i].starts_with("parallel(");
    let clean = spread(
        &all,
        all.iter().zip(&polls).filter(|(f, p)| !p.is_empty() || (0..f.lines.len()).any(|i| cleaned(f, i))).map(|(f, _)| f.name).collect(),
    );
    for (f, polls) in all.iter().zip(&polls) {
        let places: Vec<usize> =
            (0..f.lines.len()).filter(|i| polls.contains(i) || cleaned(f, *i) || f.calls[*i].iter().any(|c| clean.contains(c))).collect();
        let held = held(f, &places);
        if !held.is_empty() {
            out += &format!("void *volatile held[{}];\n", held.len());
        }
        for (i, l) in f.lines.iter().enumerate() {
            if let Some(name) = l.strip_prefix("@def ") {
                if let Some(k) = held.iter().position(|h| *h == name) {
                    out += &format!("held[{k}] = (void *){name};\n");
                }
            } else if polls.contains(&i) {
                out += "POLL();\n";
            } else if !l.starts_with('@') {
                out += l;
                out.push('\n');
            }
        }
    }
    out
}

/// The pointers that are used again after one of these places.
fn held<'a>(f: &Function<'a>, places: &[usize]) -> Vec<&'a str> {
    let mut seen: HashMap<&str, Vec<usize>> = HashMap::new(); // the lines with this name
    let mut names = vec![];
    if places.is_empty() {
        return names;
    }
    for l in &f.lines {
        if let Some(name) = l.strip_prefix("@def ") {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    for (i, l) in f.lines.iter().enumerate() {
        for (_, w) in words(l) {
            seen.entry(w).or_default().push(i);
        }
    }
    names.retain(|name| {
        let lines = &seen[name];
        let from = f.lines.iter().position(|l| l.strip_prefix("@def ") == Some(name)).unwrap();
        let last = *lines.last().unwrap();
        // a loop goes back: what it uses, and does not make itself, is needed up to its end
        let end = f.loops.iter().filter(|l| l.0 > from && lines.iter().any(|i| l.0 < *i && *i < l.1)).map(|l| l.1).max().unwrap_or(0);
        places.iter().any(|p| *p > from && (*p < last || *p < end))
    });
    names
}
