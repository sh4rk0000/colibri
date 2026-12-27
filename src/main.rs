//! The `coli` command.

mod check;
mod command;
mod gen;
mod included;
mod names;
mod packages;
mod page;
mod ranges;
mod syntax;
mod tidy;
mod web;

use command::{program, HELP};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const RUNTIME: &str = include_str!("../runtime/colibri.c");
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// (option, zig target, end of the file name)
const TARGETS: &[(&str, &str, &str)] = &[
    ("--windows", "x86_64-windows-gnu", "-windows.exe"),
    ("--linux", "x86_64-linux-musl", "-linux"),
    ("--linux", "aarch64-linux-musl", "-linux-arm"),
    ("--mac", "aarch64-macos", "-mac"),
    ("--mac", "x86_64-macos", "-mac-intel"),
];

/// What a browser can run.
const WEB: &str = "wasm32-wasi";

fn stop(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1)
}

fn print_error(files: &syntax::Files, e: &syntax::Error) {
    if e.line == 0 {
        eprintln!("Error: {}", e.msg);
        return;
    }
    let (file, src) = (&files.names[e.file as usize], &files.texts[e.file as usize]);
    use std::io::IsTerminal;
    let color = std::io::stderr().is_terminal();
    let (red, blue, off) = if color { ("\x1b[1;31m", "\x1b[1;36m", "\x1b[0m") } else { ("", "", "") };
    eprintln!("{red}Error{off} in {file}, line {}: {}", e.line, e.msg);
    if let Some(text) = src.lines().nth(e.line.saturating_sub(1) as usize) {
        let text = text.trim_end();
        let shown = text.replace('\t', " ");
        let n = e.line.to_string();
        let pad = " ".repeat(n.len());
        let col = (e.col.saturating_sub(1) as usize).min(text.chars().count());
        eprintln!("\n  {n} | {shown}\n  {pad} | {}{red}^{off}", " ".repeat(col));
    }
    if let Some(h) = &e.hint {
        eprintln!("{blue}Hint{off}: {h}");
    }
}
fn show_error(files: &syntax::Files, e: &syntax::Error) -> ! {
    print_error(files, e);
    exit(1)
}

fn load(file: &str) -> (check::Checker, syntax::Files) {
    let mut files = syntax::Files::default();
    match syntax::parse(&mut files, Path::new(file)).and_then(check::check) {
        Ok(c) => (c, files),
        Err(e) => show_error(&files, &e),
    }
}
/// `coli check --json file.coli` is for editors: the mistakes and the functions that were not checked,
/// on one line. With `--text other.coli`, the text of that file is read from the standard input,
/// because the one on the disk is older than the one on the screen.
fn check_for_editors(args: &[String]) -> ! {
    let (file, changed) = match args {
        [file] => (file, None),
        [file, flag, changed] if flag == "--text" => (file, Some(changed)),
        _ => stop("Error: write it like this: coli check --json game.coli --text game.coli"),
    };
    let mut files = syntax::Files::default();
    if let Some(name) = changed {
        let path = PathBuf::from(name);
        match std::io::read_to_string(std::io::stdin()) {
            Ok(text) => files.ready.push((path.canonicalize().unwrap_or(path), text)),
            Err(e) => stop(&format!("Error: can't read the text of {name} ({e})")),
        }
    }
    let (mistakes, unused) = match syntax::parse(&mut files, Path::new(file)).and_then(check::check) {
        Ok(c) => (String::new(), c.unused()),
        Err(e) => {
            let name = files.names.get(e.file as usize).unwrap_or(file);
            let hint = e.hint.as_ref().map_or("null".into(), |h| json(h));
            let parts = format!("\"line\": {}, \"column\": {}, \"message\": {}, \"hint\": {hint}", e.line, e.col, json(&e.msg));
            (format!("{{\"file\": {}, {parts}}}", json(name)), vec![])
        }
    };
    let unused: Vec<String> = unused.iter().map(|f| json(f)).collect();
    println!("{{\"mistakes\": [{mistakes}], \"unchecked\": [{}]}}", unused.join(", "));
    exit(!mistakes.is_empty() as i32)
}
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

/// The program in C, and what `make` needs to know about it.
fn to_c(file: &str, web: bool) -> String {
    to_c_with(file, web, |_| ()).0
}
fn to_c_with<T>(file: &str, web: bool, look: impl Fn(&check::Checker) -> T) -> (String, T) {
    let (mut c, files) = load(file);
    if web {
        c = web::check(c).unwrap_or_else(|e| show_error(&files, &e));
    }
    let seen = look(&c);
    let more: String = included::ALL.iter().filter(|m| files.names.iter().zip(&files.included).any(|(n, i)| *i && n == m.name)).map(|m| m.c).collect();
    let c = gen::generate(&c, &files.names, &(RUNTIME.to_string() + &more), web);
    (c, seen)
}

/// Zig comes next to `coli`: in `zig/` or `toolchain/zig/`, here or in a parent folder.
fn find_zig() -> Option<PathBuf> {
    let name = if cfg!(windows) { "zig.exe" } else { "zig" };
    if let Some(p) = std::env::var_os("COLIBRI_ZIG") {
        return Some(PathBuf::from(p));
    }
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    for dir in exe.ancestors().skip(1).take(5) {
        for sub in ["zig", "toolchain/zig"] {
            let p = dir.join(sub).join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

/// Whether Apple's compiler is really installed: /usr/bin/clang always exists, but without the
/// tools it only opens a window that offers to install them.
fn apple_clang() -> bool {
    cfg!(target_os = "macos")
        && std::env::var_os("COLIBRI_ZIG").is_none()
        && ["/Library/Developer/CommandLineTools/usr/bin/clang", "/Applications/Xcode.app/Contents/Developer/usr/bin/clang"]
            .iter()
            .any(|p| Path::new(p).exists())
}

fn cache_dir() -> PathBuf {
    let home = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home("HOME").map(|h| h.join("Library/Caches"))
    } else if cfg!(windows) {
        home("LOCALAPPDATA")
    } else {
        home("XDG_CACHE_HOME").or_else(|| home("HOME").map(|h| h.join(".cache")))
    };
    let dir = base.unwrap_or_else(std::env::temp_dir).join("colibri");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        stop(&format!("Error: can't create the folder {} ({e})", dir.display()));
    }
    dir
}

/// Compiles C to a program. `target` is None for this computer.
fn compile(c: &str, target: Option<&str>, out: &Path) {
    let cache = cache_dir();
    let id = std::process::id();
    let tag = target.unwrap_or("here");
    let src = cache.join(format!("{id}-{tag}.c"));
    let tmp = cache.join(format!("{id}-{tag}.out{}", if target.map_or(cfg!(windows), |t| t.contains("windows")) { ".exe" } else { "" }));
    if let Err(e) = std::fs::write(&src, c) {
        stop(&format!("Error: can't write {} ({e})", src.display()));
    }
    let zig = find_zig();
    let mut cmd = match (&zig, target) {
        // on a Mac, the system compiler starts faster than zig
        (_, None) if apple_clang() => Command::new("/usr/bin/clang"),
        (Some(z), _) => {
            let mut c = Command::new(z);
            c.arg("cc");
            if let Some(t) = target {
                c.args(["-target", t]);
            }
            c.env("ZIG_GLOBAL_CACHE_DIR", cache.join("zig")).env("ZIG_LOCAL_CACHE_DIR", cache.join("zig"));
            c
        }
        (None, None) if !cfg!(windows) => Command::new("cc"),
        _ => stop("Error: zig is missing. Put it in a folder named `zig` next to coli (https://ziglang.org/download)"),
    };
    cmd.args(["-std=gnu11", "-O2", "-w", "-fno-strict-aliasing", "-fno-math-errno", "-ffp-contract=off"]).arg(&src).arg("-o").arg(&tmp);
    if let Ok(extra) = std::env::var("COLIBRI_CFLAGS") {
        cmd.args(extra.split_whitespace()); // for the tests of Colibri itself
    }
    if target == Some(WEB) {
        cmd.args(["-mexec-model=reactor", "-Wl,-z,stack-size=2097152"]); // twice what rt_init expects
        if c.starts_with(web::TRIES) {
            cmd.args(["-mllvm", "-wasm-enable-sjlj", "-mexception-handling"]);
        }
    } else if target.map_or(cfg!(windows), |t| t.contains("windows")) {
        cmd.args(["-lshell32", "-lws2_32", "-luser32", "-lgdi32", "-lwinmm", "-Wl,--stack,67108864"]); // 64 MB, like rt_init expects
    } else {
        cmd.arg("-lm");
    }
    if target.is_some() {
        cmd.arg("-s");
    }
    let result = cmd.output();
    let clean = || {
        let _ = std::fs::remove_file(&src);
    };
    match result {
        Err(e) => {
            clean();
            stop(&format!("Error: can't start the C compiler ({e})"))
        }
        Ok(r) if !r.status.success() => {
            let _ = std::fs::remove_file(&tmp);
            for l in String::from_utf8_lossy(&r.stderr).lines().take(15) {
                eprintln!("{l}");
            }
            stop(&format!("Error: this is a bug in Colibri, not in your program. The C file is {}", src.display()))
        }
        Ok(_) => clean(),
    }
    if std::fs::rename(&tmp, out).is_err() {
        // another disk
        if let Err(e) = std::fs::copy(&tmp, out) {
            let _ = std::fs::remove_file(&tmp);
            stop(&format!("Error: can't write {} ({e})", out.display()));
        }
        let _ = std::fs::remove_file(&tmp);
    }
}

fn run(file: &str, args: &[String]) -> ! {
    let c = to_c(file, false);
    let mut h = DefaultHasher::new();
    (&c, VERSION, std::env::var("COLIBRI_CFLAGS").ok()).hash(&mut h);
    let dir = cache_dir().join("run");
    let _ = std::fs::create_dir_all(&dir);
    let exe = dir.join(format!("{:016x}{}", h.finish(), std::env::consts::EXE_SUFFIX));
    if !exe.exists() {
        // forget programs that were not used for a week
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let age = f.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok());
            if age.is_some_and(|a| a.as_secs() > 7 * 86400) {
                let _ = std::fs::remove_file(f.path());
            }
        }
        compile(&c, None, &exe);
    }
    let mut cmd = Command::new(&exe);
    cmd.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let e = cmd.exec();
        stop(&format!("Error: can't start the program ({e})"))
    }
    #[cfg(not(unix))]
    match cmd.status() {
        Ok(s) => exit(s.code().unwrap_or(1)),
        Err(e) => stop(&format!("Error: can't start the program ({e})")),
    }
}

fn build(opts: &[String]) {
    let mut name = None;
    let mut file = None;
    let mut systems: Vec<&str> = vec![];
    let (mut web, mut with) = (false, vec![]);
    let mut it = opts.iter();
    while let Some(o) = it.next() {
        match o.as_str() {
            "-o" => name = Some(it.next().unwrap_or_else(|| stop("Error: -o needs a name after it")).clone()),
            "--windows" | "--linux" | "--mac" => systems.push(o),
            "--web" => web = true,
            "--with" => with.push(it.next().unwrap_or_else(|| stop("Error: --with needs the name of a file or a folder")).clone()),
            f if !f.starts_with('-') && file.is_none() => file = Some(f),
            _ => stop(&format!("Error: I don't know the option {o}\nHint: coli build game.coli --windows --linux --mac --web -o name")),
        }
    }
    let file = &program(file, "build");
    let name = name.unwrap_or_else(|| Path::new(file).with_extension("").to_string_lossy().into_owned());
    if web {
        build_page(file, &name, &with);
        if systems.is_empty() {
            return;
        }
    } else if !with.is_empty() {
        stop("Error: --with is only for --web: the other programs find their files on the computer");
    }
    let c = to_c(file, false);
    let picked: Vec<_> = TARGETS.iter().filter(|t| systems.is_empty() || systems.contains(&t.0)).collect();
    std::thread::scope(|s| {
        for t in picked {
            let (c, name) = (&c, &name);
            s.spawn(move || {
                let out = format!("{name}{}", t.2);
                compile(c, Some(t.1), Path::new(&out));
                let size = std::fs::metadata(&out).map_or(0, |m| m.len() / 1024);
                println!("made {out} ({size} KB)");
            });
        }
    });
}

fn build_page(file: &str, name: &str, with: &[String]) {
    let (c, files) = to_c_with(file, true, |c| page::files(c, Path::new(file), with));
    let out = format!("{}.html", name.strip_suffix(".html").unwrap_or(name));
    let code = cache_dir().join(format!("{}.wasm", std::process::id()));
    compile(&c, Some(WEB), &code);
    let title = Path::new(file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let page = std::fs::read(&code).map(|b| page::make(&title, &b, &files));
    let _ = std::fs::remove_file(&code);
    if let Err(e) = page.and_then(|p| std::fs::write(&out, p)) {
        stop(&format!("Error: can't write {out} ({e})"));
    }
    let size = std::fs::metadata(&out).map_or(0, |m| m.len() / 1024);
    let names: Vec<&str> = files.inside.iter().map(|f| f.0.as_str()).collect();
    println!("made {out} ({size} KB){}{}", if names.is_empty() { "" } else { " with " }, names.join(", "));
    if !files.left_out.is_empty() {
        println!("not inside, because the program writes it: {} (--with puts it in)", files.left_out.join(", "));
    }
}

fn start() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = args.get(1..).unwrap_or_default();
    let file = |cmd| program(after.first().map(|s| s.as_str()), cmd);
    match args.first().map(|s| s.as_str()) {
        None | Some("help" | "--help" | "-h") => print!("{HELP}"),
        Some(cmd) if !cmd.ends_with(".coli") && after.first().is_some_and(|a| a == "--help" || a == "-h") => print!("{HELP}"),
        Some("version" | "--version" | "-v") => println!("colibri {VERSION}"),
        Some("new") => command::new(after.first()),
        Some("run") => run(&file("run"), &args[2..]),
        Some("build") => build(after),
        Some("check") if after.first().is_some_and(|a| a == "--json") => check_for_editors(&args[2..]),
        Some("check") => {
            let unused = load(&file("check")).0.unused();
            println!("No mistakes found.");
            if !unused.is_empty() {
                println!("Not checked, because nothing uses them yet: {}", unused.join(", "));
            }
        }
        Some("tidy") => {
            let (options, places): (Vec<_>, Vec<_>) = after.iter().cloned().partition(|a| a.starts_with('-'));
            if let Some(o) = options.iter().find(|o| *o != "--check") {
                stop(&format!("Error: I don't know the option {o}\nHint: coli tidy --check game.coli"));
            }
            if places.is_empty() {
                program(None, "tidy");
            }
            if !tidy::run(&places, !options.is_empty()) {
                exit(1);
            }
        }
        Some("add") => packages::add(after),
        Some("remove") => packages::remove(after),
        Some(what @ ("update" | "uninstall")) => command::installer(what),
        Some("c") if after.first().is_some_and(|a| a == "--web") => print!("{}", to_c(&program(after.get(1).map(|s| s.as_str()), "c"), true)),
        Some("c") => print!("{}", to_c(&file("c"), false)), // for people who work on Colibri
        Some(f) if f.ends_with(".coli") => run(&program(Some(f), "run"), after),
        Some(x) => command::unknown(x),
    }
}

fn main() {
    // deep programs need a deep stack; a small computer can refuse the biggest one
    let t = [30, 28, 26].iter().find_map(|n| std::thread::Builder::new().stack_size(1 << n).spawn(start).ok());
    if t.expect("start").join().is_err() {
        exit(101);
    }
}
