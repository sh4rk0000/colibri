//! The `coli` command.

/// All that `coli` says goes through these two, that show it in the language of the user.
/// `print` and `std::eprintln` are for what must stay as it is.
/// When nobody reads it any more, like in `coli build app.coli | head -1`, the work goes on.
macro_rules! print {
    ($($x:tt)*) => { drop(std::io::Write::write_all(&mut std::io::stdout(), format!($($x)*).as_bytes())) };
}
macro_rules! println {
    ($($x:tt)*) => { print!("{}\n", crate::language::lines(&format!($($x)*))) };
}
macro_rules! eprintln {
    ($($x:tt)*) => { std::eprintln!("{}", crate::language::lines(&format!($($x)*))) };
}

mod alone;
mod blocks;
mod check;
mod command;
mod debugger;
mod find;
mod gen;
mod https;
mod included;
mod json;
mod language;
mod names;
mod official;
mod packages;
mod page;
mod ranges;
mod ready;
#[path = "../playground/src/run.rs"]
#[allow(dead_code)] // some of it is for the web page
mod run;
mod speed;
mod step;
mod syntax;
mod tidy;
mod together;
mod trace;
mod tree;
mod watch;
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
/// What `coli run` makes, when zig does it: the same as `coli build` for this system, so that the
/// libraries prepared in the downloads serve for both.
const HERE: &str = if cfg!(windows) {
    "x86_64-windows-gnu"
} else if cfg!(target_os = "macos") {
    if cfg!(target_arch = "aarch64") { "aarch64-macos" } else { "x86_64-macos" }
} else if cfg!(target_arch = "aarch64") {
    "aarch64-linux-musl"
} else {
    "x86_64-linux-musl"
};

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
    let say = |color: &str, text: &str| {
        let text = language::say(text);
        let (word, rest) = text.split_at(text.find(|c: char| !c.is_alphabetic()).unwrap_or(0));
        std::eprintln!("{color}{word}{off}{rest}");
    };
    say(red, &format!("Error in {file}, line {}: {}", e.line, e.msg));
    if let Some(text) = src.lines().nth(e.line.saturating_sub(1) as usize) {
        let text = text.trim_end();
        let shown = text.replace('\t', " ");
        let n = e.line.to_string();
        let pad = " ".repeat(n.len());
        let col = (e.col.saturating_sub(1) as usize).min(text.chars().count());
        std::eprintln!("\n  {n} | {shown}\n  {pad} | {}{red}^{off}", " ".repeat(col));
    }
    if let Some(h) = &e.hint {
        say(blue, &format!("Hint: {h}"));
    }
}
fn show_error(files: &syntax::Files, e: &syntax::Error) -> ! {
    print_error(files, e);
    exit(1)
}

fn load(file: &str) -> (check::Checker, syntax::Files) {
    let mut files = syntax::Files::default();
    files.ready.extend(blocks::unsaved());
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
        _ => stop("Error: write it like this: coli check --json app.coli --text app.coli"),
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
            let say = |t: &str| json(&language::say(t));
            let hint = e.hint.as_ref().map_or("null".into(), |h| say(h));
            // all that a person reads, ready to be shown
            let text = language::lines(&e.hint.as_ref().map_or(e.msg.clone(), |h| format!("{}\nHint: {h}", e.msg)));
            let parts = format!("\"line\": {}, \"column\": {}, \"message\": {}, \"hint\": {hint}, \"text\": {}", e.line, e.col, say(&e.msg), json(&text));
            (format!("{{\"file\": {}, {parts}}}", json(name)), vec![])
        }
    };
    let unused: Vec<String> = unused.iter().map(|f| json(f)).collect();
    print!("{{\"mistakes\": [{mistakes}], \"unchecked\": [{}]}}\n", unused.join(", "));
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

/// The program in C, the runtime then the rest, and what `look` finds in it.
fn to_c_with<T>(file: &str, web: bool, look: impl Fn(&check::Checker) -> T) -> ((String, String), T) {
    let (c, files) = load(file);
    if let Some(at) = web.then(|| web::cannot(&c)).flatten() {
        let e = syntax::err_hint::<()>(at, "a web page can't open connections, and nobody can visit it", "web.get and web.post work, for the sites that allow it");
        show_error(&files, &e.unwrap_err())
    }
    let seen = look(&c);
    (program_code(&c, &files, web, false), seen)
}
/// `lines`: with the lines of the program, for `coli speed`.
fn program_code(c: &check::Checker, files: &syntax::Files, web: bool, lines: bool) -> (String, String) {
    let modules = || included::ALL.iter().filter(|m| files.names.iter().zip(&files.included).any(|(n, i)| *i && n == m.name));
    let words = language::for_programs(&modules().map(|m| m.name).collect::<Vec<_>>());
    let more: String = modules().map(|m| m.c).collect();
    let runtime = words + RUNTIME + &more;
    let runtime = if lines { speed::prepare(&runtime) } else { runtime };
    let (front, program) = gen::generate(c, &files.names, &runtime, web, lines);
    let asks = modules().any(|m| m.name == "web") && program.contains("site_https(");
    (if asks { https::FRONT.to_string() + &front } else { front }, program)
}
fn to_c(file: &str) -> (String, String) {
    to_c_with(file, false, |_| ()).0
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

/// On Windows, `canonicalize` gives \\?\C:\zig, which is not understood everywhere.
fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix("\\\\?\\")) {
        Some(s) if !s.starts_with("UNC") => s.into(),
        _ => p,
    }
}

/// Apple's compiler, if it is really installed: /usr/bin/clang always exists, but without the
/// tools it only opens a window that offers to install them. They can also be there and not start: for
/// the Intel `coli` when they are only for Apple chips, or before their license is accepted.
fn apple_clang() -> Option<&'static Path> {
    static STARTS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !cfg!(target_os = "macos") || std::env::var_os("COLIBRI_ZIG").is_some() {
        return None;
    }
    ["/Library/Developer/CommandLineTools/usr/bin/clang", "/Applications/Xcode.app/Contents/Developer/usr/bin/clang"].iter().map(Path::new).find(|p| p.exists())
        .filter(|_| *STARTS.get_or_init(|| Command::new("/usr/bin/clang").arg("--version").output().is_ok_and(|o| o.status.success())))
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
    let ours = std::env::var_os("COLIBRI_CACHE").map(PathBuf::from); // for the tests of Colibri itself
    let dir = ours.unwrap_or_else(|| base.unwrap_or_else(std::env::temp_dir).join("colibri"));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        stop(&format!("Error: can't create the folder {} ({e})", dir.display()));
    }
    dir
}

/// Rust asks some luck to the system to protect its tables.
fn random_number() -> u64 {
    use std::hash::BuildHasher;
    std::hash::RandomState::new().hash_one(0)
}

/// Seconds since a file or a folder was made.
fn age(p: &Path) -> Option<u64> {
    Some(p.metadata().ok()?.modified().ok()?.elapsed().ok()?.as_secs())
}

/// Once a day, forgets what was made more than a week ago, and what interrupted runs left.
fn clean(cache: &Path) {
    let done = cache.join("cleaned");
    if age(&done).is_some_and(|a| a < 86400) || std::fs::write(&done, "").is_err() {
        return;
    }
    for dir in ["run", "runtime", "https", "work"] {
        for f in std::fs::read_dir(cache.join(dir)).into_iter().flatten().flatten() {
            let p = f.path();
            if age(&p).is_some_and(|a| a > 7 * 86400) {
                let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            }
        }
    }
}

/// The C compiler for one system.
struct Compiler {
    program: PathBuf,
    target: Option<&'static str>,
    windows: bool,
    /// Where zig keeps the C libraries that it prepares for each system.
    zig: Option<PathBuf>,
    /// Changes when the compiler does. None for a compiler that we know nothing about.
    version: Option<u64>,
}
impl Compiler {
    /// Without a target: for this computer.
    fn find(target: Option<&'static str>, cache: &Path) -> Compiler {
        let windows = target.map_or(cfg!(windows), |t| t.contains("windows"));
        let version = |p: &Path| {
            let m = p.metadata().ok()?;
            let mut h = DefaultHasher::new();
            (p, m.len(), m.modified().ok()).hash(&mut h);
            Some(h.finish())
        };
        // on a Mac, the system compiler starts faster than zig
        if let (None, Some(clang)) = (target, apple_clang()) {
            return Compiler { program: "/usr/bin/clang".into(), target, windows, zig: None, version: version(clang) };
        }
        match find_zig() {
            Some(program) => {
                let program = plain(program.canonicalize().unwrap_or(program));
                let zig = ready::find(&program, cache).unwrap_or_else(|| cache.join("zig"));
                Compiler { version: version(&program), program, target, windows, zig: Some(zig) }
            }
            None if target.is_none() && !windows => Compiler { program: "cc".into(), target, windows, zig: None, version: None },
            None => stop("Error: zig is missing. Put it in a folder named `zig` next to coli (https://ziglang.org/download)"),
        }
    }
    fn command(&self, work: &Path) -> Command {
        let mut c = Command::new(&self.program);
        if let Some(zig) = &self.zig {
            // from its own folder, zig writes "lib/..." and not where it is on this computer: so the
            // libraries prepared somewhere else are still good
            if let Some(folder) = self.program.parent() {
                c.current_dir(folder);
            }
            c.arg("cc").env("ZIG_GLOBAL_CACHE_DIR", zig).env("ZIG_LOCAL_CACHE_DIR", work.join("zig"));
            c.args(["-target", self.target.unwrap_or(HERE)]);
        }
        #[cfg(target_arch = "x86_64")]
        if self.zig.is_some() && self.target.is_none() {
            // this program stays on this computer: it can use all of the processor. Said this way only
            // for our own file: -mavx2 would also make zig prepare the C libraries again
            for (has, feature) in [
                (is_x86_feature_detected!("avx2"), "+avx2"),
                (is_x86_feature_detected!("bmi1"), "+bmi"),
                (is_x86_feature_detected!("bmi2"), "+bmi2"),
                (is_x86_feature_detected!("lzcnt"), "+lzcnt"),
                (is_x86_feature_detected!("popcnt"), "+popcnt"),
            ] {
                if has {
                    c.args(["-Xclang", "-target-feature", "-Xclang", feature]);
                }
            }
        }
        c.args(["-std=gnu11", "-O2", "-w", "-fno-strict-aliasing", "-fno-math-errno", "-ffp-contract=off"]);
        if let Ok(extra) = std::env::var("COLIBRI_CFLAGS") {
            c.args(extra.split_whitespace()); // for the tests of Colibri itself
        }
        c
    }
    /// A file that exists when zig has already prepared the libraries of this system.
    fn prepared(&self) -> Option<PathBuf> {
        let size = self.program.metadata().map_or(0, |m| m.len());
        Some(self.zig.as_ref()?.join(format!("{}-{size}", self.target.unwrap_or(HERE))))
    }
}

/// The compiler reads the runtime once, and keeps what it understood in a file (a "precompiled
/// header"): the next programs start from there. None if that doesn't work here.
fn precompile(front: &str, cc: &Compiler, cache: &Path, work: &Path) -> Option<PathBuf> {
    let mut h = DefaultHasher::new();
    (front, cc.version?, cc.target, std::env::var("COLIBRI_CFLAGS").ok()).hash(&mut h);
    let dir = cache.join("runtime");
    let done = dir.join(format!("{:016x}.pch", h.finish()));
    if !done.exists() {
        // several `coli` may do this at once: whole files take their place in one step
        std::fs::create_dir_all(&dir).ok()?;
        let (text, new) = (done.with_extension("h"), work.join("new.pch"));
        if !text.exists() {
            std::fs::write(work.join("new.h"), front).ok()?;
            let _ = std::fs::rename(work.join("new.h"), &text);
        }
        let mut c = cc.command(work);
        if front.contains(speed::FRONT) {
            c.args(speed::OPTIONS);
        }
        c.args(["-Xclang", "-fno-pch-timestamp", "-x", "c-header"]).arg(&text).arg("-o").arg(&new);
        if !c.output().ok()?.status.success() {
            return None;
        }
        let _ = std::fs::rename(&new, &done); // on Windows it can fail when another one was faster
    }
    done.exists().then_some(done)
}

/// Compiles C to a program: `front` is the runtime, the same for many programs.
fn compile(front: &str, program: &str, target: Option<&'static str>, out: &Path) {
    let cache = cache_dir();
    let cc = Compiler::find(target, &cache);
    // everything temporary is in a folder of our own
    let work = cache.join("work").join(format!("{}-{}", std::process::id(), target.unwrap_or("here")));
    let (src, tmp) = (work.join("program.c"), work.join(if cc.windows { "program.exe" } else { "program" }));
    let write = |text: &[&str]| {
        if let Err(e) = std::fs::create_dir_all(&work).and_then(|_| std::fs::write(&src, text.concat())) {
            let _ = std::fs::remove_dir_all(&work);
            stop(&format!("Error: can't write {} ({e})", src.display()));
        }
    };
    let https = if front.starts_with(https::FRONT) { https::library(&cc, &cache, &work) } else { vec![] };
    let no_compiler = |e: &std::io::Error| -> ! {
        let _ = std::fs::remove_dir_all(&work);
        stop(&format!("Error: can't start the C compiler ({e})"))
    };
    let make = |ready: Option<&Path>| {
        let mut c = cc.command(&work);
        if let Some(p) = ready {
            c.arg("-include-pch").arg(p);
        }
        let mut from = src.clone();
        if front.contains(speed::FRONT) {
            // the compiler stops at the assembly language, where we write down which line is where
            from = work.join("program.s");
            c.args(speed::OPTIONS).arg("-S").arg(&src).arg("-o").arg(&from);
            let r = c.output();
            if !r.as_ref().is_ok_and(|r| r.status.success()) {
                return r.unwrap_or_else(|e| no_compiler(&e));
            }
            if let Err(e) = speed::write_places(&from) {
                let _ = std::fs::remove_dir_all(&work);
                stop(&format!("Error: can't write {} ({e})", from.display()));
            }
            c = cc.command(&work);
        }
        c.arg(&from).args(&https).arg("-o").arg(&tmp);
        if target == Some(WEB) {
            c.args(["-mexec-model=reactor", "-Wl,-z,stack-size=2097152"]); // twice what rt_init expects
            if front.starts_with(web::TRIES) {
                c.args(["-mllvm", "-wasm-enable-sjlj", "-mexception-handling"]);
            }
        } else if cc.windows {
            c.args(["-lshell32", "-lws2_32", "-luser32", "-lgdi32", "-lwinmm", "-Wl,--stack,67108864"]); // 64 MB, like rt_init expects
        } else {
            c.arg("-lm");
        }
        if !https.is_empty() {
            if cc.windows {
                c.arg("-lbcrypt");
            }
            // only the parts that are really used
            c.arg(if target.map_or(cfg!(target_os = "macos"), |t| t.contains("macos")) { "-Wl,-dead_strip" } else { "-Wl,--gc-sections" });
        }
        if cc.zig.is_some() {
            c.arg("-s"); // always: zig has other C libraries for programs without it
        }
        c.output().unwrap_or_else(|e| no_compiler(&e))
    };
    write(&[program]);
    let quick = target != Some(WEB) && precompile(front, &cc, &cache, &work).is_some_and(|p| {
        let ok = make(Some(&p)).status.success();
        if !ok {
            // damaged, or made by another compiler
            let _ = std::fs::remove_file(&p);
            let _ = std::fs::remove_file(p.with_extension("h"));
        }
        ok
    });
    if !quick {
        write(&[front, program]);
        let r = make(None);
        if !r.status.success() {
            // is the disk full?
            if let Err(e) = std::fs::write(work.join("room"), vec![1; 4 << 20]) {
                let _ = std::fs::remove_dir_all(&work);
                stop(&format!("Error: can't write in the folder {} ({e})", cache.display()));
            }
            for l in String::from_utf8_lossy(&r.stderr).lines().take(15) {
                std::eprintln!("{l}");
            }
            stop(&format!("Error: this is a bug in Colibri, not in your program. The C file is {}", src.display()))
        }
    }
    if let Some(p) = cc.prepared() {
        let _ = std::fs::write(p, "");
    }
    let moved = std::fs::rename(&tmp, out).or_else(|_| match target {
        None if out.exists() => Ok(()), // another coli made the same program, and Windows is running it
        _ => std::fs::copy(&tmp, out).map(|_| ()), // to another disk
    });
    let _ = std::fs::remove_dir_all(&work);
    if let Err(e) = moved {
        stop(&format!("Error: can't write {} ({e})", out.display()));
    }
}

fn say_ready() {
    use std::io::IsTerminal;
    static ONCE: std::sync::Once = std::sync::Once::new();
    if std::io::stderr().is_terminal() {
        ONCE.call_once(|| eprintln!("Getting ready, only the first time (it can take a minute)..."));
    }
}
/// The first time, zig prepares the C libraries of a system, and that is long.
fn say_first_time(targets: &[Option<&'static str>]) {
    let cache = cache_dir();
    let new = |t: &Option<&'static str>| Compiler::find(*t, &cache).prepared().is_some_and(|p| !p.exists());
    if targets.iter().any(new) {
        say_ready();
    }
}

/// The compiled program, and whether it was there already.
fn made((front, program): &(String, String)) -> (PathBuf, bool) {
    let mut h = DefaultHasher::new();
    (front, program, VERSION, std::env::var("COLIBRI_CFLAGS").ok()).hash(&mut h);
    let cache = cache_dir();
    let dir = cache.join("run");
    let _ = std::fs::create_dir_all(&dir);
    let exe = dir.join(format!("{:016x}{}", h.finish(), std::env::consts::EXE_SUFFIX));
    if exe.metadata().is_ok_and(|m| m.len() > 0) { // a power cut can leave an empty file
        return (exe, true);
    }
    clean(&cache);
    say_first_time(&[None]);
    compile(front, program, None, &exe);
    (exe, false)
}

fn run(file: &str, args: &[String]) -> ! {
    let code = to_c(file);
    let (exe, old) = made(&code);
    let start = || -> std::io::Error {
        let mut cmd = Command::new(&exe);
        cmd.args(args);
        #[cfg(unix)]
        return std::os::unix::process::CommandExt::exec(&mut cmd);
        #[cfg(not(unix))]
        match cmd.spawn() {
            Ok(mut p) => {
                let _job = together::Together::new(&p);
                exit(p.wait().ok().and_then(|s| s.code()).unwrap_or(1))
            }
            Err(e) => e,
        }
    };
    let mut why = start(); // it only comes back if the file is damaged, or was just cleaned by another coli
    if old {
        let _ = std::fs::remove_file(&exe);
        made(&code);
        why = start();
    }
    stop(&format!("Error: can't start the program ({why})"))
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
            _ => stop(&format!("Error: I don't know the option {o}\nHint: coli build app.coli --windows --linux --mac --web -o name")),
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
    let (front, code) = to_c(file);
    let picked: Vec<_> = TARGETS.iter().filter(|t| systems.is_empty() || systems.contains(&t.0)).collect();
    clean(&cache_dir());
    say_first_time(&picked.iter().map(|t| Some(t.1)).collect::<Vec<_>>());
    std::thread::scope(|s| {
        for t in picked {
            let (front, code, name) = (&front, &code, &name);
            s.spawn(move || {
                let out = format!("{name}{}", t.2);
                compile(front, code, Some(t.1), Path::new(&out));
                let size = std::fs::metadata(&out).map_or(0, |m| m.len() / 1024);
                println!("made {out} ({size} KB)");
            });
        }
    });
}

fn build_page(file: &str, name: &str, with: &[String]) {
    let ((front, code), files) = to_c_with(file, true, |c| page::files(c, Path::new(file), with));
    let out = format!("{}.html", name.strip_suffix(".html").unwrap_or(name));
    say_first_time(&[Some(WEB)]);
    let made = cache_dir().join(format!("{}.wasm", std::process::id()));
    compile(&front, &code, Some(WEB), &made);
    let title = Path::new(file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let page = std::fs::read(&made).map(|b| page::make(&title, &b, &files));
    let _ = std::fs::remove_file(&made);
    if let Err(e) = page.and_then(|p| std::fs::write(&out, p)) {
        stop(&format!("Error: can't write {out} ({e})"));
    }
    let size = std::fs::metadata(&out).map_or(0, |m| m.len() / 1024);
    let names: Vec<&str> = files.inside.iter().map(|f| f.0.as_str()).collect();
    if names.is_empty() {
        println!("made {out} ({size} KB)");
    } else {
        println!("made {out} ({size} KB) with {}", names.join(", "));
    }
    if !files.left_out.is_empty() {
        println!("not inside, because the program writes it: {} (--with puts it in)", files.left_out.join(", "));
    }
    if !files.links.is_empty() {
        println!("not inside, because these are links to other places: {}", files.links.join(", "));
    }
}

fn start() {
    let args = std::env::args_os().skip(1).map(|a| a.into_string());
    let args: Vec<String> = args.map(|a| a.unwrap_or_else(|a| stop(&format!("Error: {} is not written in UTF-8", a.to_string_lossy())))).collect();
    let after = args.get(1..).unwrap_or_default();
    let file = |cmd| program(after.first().map(|s| s.as_str()), cmd);
    match args.first().map(|s| s.as_str()) {
        None | Some("help" | "--help" | "-h") => print!("{}", language::lines(HELP)),
        Some(cmd) if !cmd.ends_with(".coli") && after.first().is_some_and(|a| a == "--help" || a == "-h") => print!("{}", language::lines(HELP)),
        Some("version" | "--version" | "-v") => println!("colibri {VERSION}"),
        Some("new") => command::new(after.first()),
        Some("blocks") => blocks::start(after),
        Some("run") => run(&file("run"), &args[2..]),
        Some("watch") => watch::start(&file("watch"), &args[2..]),
        Some("step") => step::start(after),
        Some("speed") => speed::run(&file("speed"), &args[2..]),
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
                stop(&format!("Error: I don't know the option {o}\nHint: coli tidy --check app.coli"));
            }
            if places.is_empty() {
                program(None, "tidy");
            }
            if !tidy::run(&places, !options.is_empty()) {
                exit(1);
            }
        }
        Some("add") => packages::add(after),
        Some("find") => find::find(after),
        Some("remove") => packages::remove(after),
        Some(what @ ("update" | "uninstall")) => command::installer(what),
        Some("c") => { // for people who work on Colibri
            let web = after.first().is_some_and(|a| a == "--web");
            let file = program(after.get(web as usize).map(|s| s.as_str()), "c");
            let (front, code) = to_c_with(&file, web, |_| ()).0;
            print!("{front}{code}")
        }
        Some(f) if f.ends_with(".coli") => run(&program(Some(f), "run"), after),
        Some(x) => command::unknown(x),
    }
}

/// Where our stack is nearly full: 1/8 of it is left.
static STACK_END: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn main() {
    // deep programs need a deep stack; a small computer can refuse the biggest one
    let run = |size: usize| {
        let top = 0u8;
        STACK_END.store((&raw const top as usize).saturating_sub(size / 8 * 7), std::sync::atomic::Ordering::Relaxed);
        start()
    };
    let t = [30, 28, 26].iter().find_map(|n| std::thread::Builder::new().stack_size(1 << n).spawn(move || run(1 << n)).ok());
    if t.expect("start").join().is_err() {
        exit(101);
    }
}
