//! The `coli` command.

mod check;
mod gen;
mod included;
mod names;
mod packages;
mod syntax;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const RUNTIME: &str = include_str!("../runtime/colibri.c");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "\
Colibri, the tiny fast language

  coli run game.coli        run a program
  coli build game.coli      make the programs for Windows, Linux and Mac
  coli check game.coli      look for mistakes without running

  coli add table            get a package, then write `import table`
  coli add user/project     the same, from github.com/user/project
  coli add                  get again all those of packages.txt
  coli remove table

Options for build:
  --windows  --linux  --mac    only these systems
  -o name                      name of the program

Other:
  coli version
";

/// (option, zig target, end of the file name)
const TARGETS: &[(&str, &str, &str)] = &[
    ("--windows", "x86_64-windows-gnu", "-windows.exe"),
    ("--linux", "x86_64-linux-musl", "-linux"),
    ("--linux", "aarch64-linux-musl", "-linux-arm"),
    ("--mac", "aarch64-macos", "-mac"),
    ("--mac", "x86_64-macos", "-mac-intel"),
];

fn stop(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1)
}

fn show_error(files: &syntax::Files, e: &syntax::Error) -> ! {
    if e.line == 0 {
        stop(&format!("Error: {}", e.msg));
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
    exit(1)
}

fn load(file: &str) -> (check::Checker, syntax::Files) {
    let mut files = syntax::Files::default();
    match syntax::parse(&mut files, Path::new(file)).and_then(check::check) {
        Ok(c) => (c, files),
        Err(e) => show_error(&files, &e),
    }
}
fn to_c(file: &str) -> (String, String) {
    let (c, files) = load(file);
    let more: String = included::ALL.iter().filter(|m| files.names.iter().zip(&files.included).any(|(n, i)| *i && n == m.name)).map(|m| m.c).collect();
    gen::generate(&c, &files.names, &(RUNTIME.to_string() + &more))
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

/// Apple's compiler, if it is really installed: /usr/bin/clang always exists, but without the
/// tools it only opens a window that offers to install them.
fn apple_clang() -> Option<&'static Path> {
    if !cfg!(target_os = "macos") || std::env::var_os("COLIBRI_ZIG").is_some() {
        return None;
    }
    ["/Library/Developer/CommandLineTools/usr/bin/clang", "/Applications/Xcode.app/Contents/Developer/usr/bin/clang"].iter().map(Path::new).find(|p| p.exists())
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
    for dir in ["run", "runtime", "work"] {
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
                // the downloads of Colibri have the libraries already, next to zig
                let ready = program.with_file_name("ready");
                let zig = if std::fs::write(ready.join("used"), "").is_ok() { ready } else { cache.join("zig") };
                Compiler { version: version(&program), program, target, windows, zig: Some(zig) }
            }
            None if target.is_none() && !windows => Compiler { program: "cc".into(), target, windows, zig: None, version: None },
            None => stop("Error: zig is missing. Put it in a folder named `zig` next to coli (https://ziglang.org/download)"),
        }
    }
    fn command(&self, work: &Path) -> Command {
        let mut c = Command::new(&self.program);
        if let Some(zig) = &self.zig {
            c.arg("cc").env("ZIG_GLOBAL_CACHE_DIR", zig).env("ZIG_LOCAL_CACHE_DIR", work.join("zig"));
        }
        if let Some(t) = self.target {
            c.args(["-target", t]);
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        if self.target.is_none() {
            // the same libraries as `coli build`, but the program can use all of this processor
            c.args(["-target", "x86_64-windows-gnu"]);
            for (has, flag) in [
                (is_x86_feature_detected!("avx2"), "-mavx2"),
                (is_x86_feature_detected!("bmi1"), "-mbmi"),
                (is_x86_feature_detected!("bmi2"), "-mbmi2"),
                (is_x86_feature_detected!("lzcnt"), "-mlzcnt"),
                (is_x86_feature_detected!("popcnt"), "-mpopcnt"),
            ] {
                if has {
                    c.arg(flag);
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
        let same = if cfg!(windows) { "x86_64-windows-gnu" } else { "here" };
        Some(self.zig.as_ref()?.join(format!("{}-{size}", self.target.unwrap_or(same))))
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
    let make = |ready: Option<&Path>| {
        let mut c = cc.command(&work);
        if let Some(p) = ready {
            c.arg("-include-pch").arg(p);
        }
        c.arg(&src).arg("-o").arg(&tmp);
        if cc.windows {
            c.args(["-lshell32", "-lws2_32", "-luser32", "-lgdi32", "-lwinmm", "-Wl,--stack,67108864"]); // 64 MB, like rt_init expects
        } else {
            c.arg("-lm");
        }
        if target.is_some() {
            c.arg("-s");
        }
        c.output().unwrap_or_else(|e| {
            let _ = std::fs::remove_dir_all(&work);
            stop(&format!("Error: can't start the C compiler ({e})"))
        })
    };
    write(&[program]);
    let quick = precompile(front, &cc, &cache, &work).is_some_and(|p| {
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
                eprintln!("{l}");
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

/// The first time, zig prepares the C libraries of a system, and that is long.
fn say_first_time(targets: &[Option<&'static str>]) {
    use std::io::IsTerminal;
    let cache = cache_dir();
    let new = |t: &Option<&'static str>| Compiler::find(*t, &cache).prepared().is_some_and(|p| !p.exists());
    if std::io::stderr().is_terminal() && targets.iter().any(new) {
        eprintln!("Getting ready, only the first time (it can take a minute)...");
    }
}

fn run(file: &str, args: &[String]) -> ! {
    let (front, program) = to_c(file);
    let mut h = DefaultHasher::new();
    (&front, &program, VERSION, std::env::var("COLIBRI_CFLAGS").ok()).hash(&mut h);
    let cache = cache_dir();
    let dir = cache.join("run");
    let _ = std::fs::create_dir_all(&dir);
    let exe = dir.join(format!("{:016x}{}", h.finish(), std::env::consts::EXE_SUFFIX));
    let start = || -> std::io::Error {
        let mut cmd = Command::new(&exe);
        cmd.args(args);
        #[cfg(unix)]
        return std::os::unix::process::CommandExt::exec(&mut cmd);
        #[cfg(not(unix))]
        match cmd.status() {
            Ok(s) => exit(s.code().unwrap_or(1)),
            Err(e) => e,
        }
    };
    if exe.metadata().is_ok_and(|m| m.len() > 0) { // a power cut can leave an empty file
        start(); // it only comes back if the file is damaged, or was just cleaned by another coli
        let _ = std::fs::remove_file(&exe);
    }
    clean(&cache);
    say_first_time(&[None]);
    compile(&front, &program, None, &exe);
    stop(&format!("Error: can't start the program ({})", start()))
}

fn build(file: &str, opts: &[String]) {
    let mut name = None;
    let mut systems: Vec<&str> = vec![];
    let mut it = opts.iter();
    while let Some(o) = it.next() {
        match o.as_str() {
            "-o" => name = Some(it.next().unwrap_or_else(|| stop("Error: -o needs a name after it")).clone()),
            "--windows" | "--linux" | "--mac" => systems.push(o),
            _ => stop(&format!("Error: I don't know the option {o}\n\n{HELP}")),
        }
    }
    let (front, program) = to_c(file);
    let name = name.unwrap_or_else(|| Path::new(file).with_extension("").to_string_lossy().into_owned());
    let picked: Vec<_> = TARGETS.iter().filter(|t| systems.is_empty() || systems.contains(&t.0)).collect();
    clean(&cache_dir());
    say_first_time(&picked.iter().map(|t| Some(t.1)).collect::<Vec<_>>());
    std::thread::scope(|s| {
        for t in picked {
            let (front, program, name) = (&front, &program, &name);
            s.spawn(move || {
                let out = format!("{name}{}", t.2);
                compile(front, program, Some(t.1), Path::new(&out));
                let size = std::fs::metadata(&out).map_or(0, |m| m.len() / 1024);
                println!("made {out} ({size} KB)");
            });
        }
    });
}

fn start() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let need_file = || args.get(1).map(|s| s.as_str()).unwrap_or_else(|| stop(&format!("Error: which file?\n\n{HELP}")));
    match args.first().map(|s| s.as_str()) {
        None | Some("help" | "--help" | "-h") => print!("{HELP}"),
        Some("version" | "--version" | "-v") => println!("colibri {VERSION}"),
        Some("run") => run(need_file(), &args[2..]),
        Some("build") => build(need_file(), &args[2..]),
        Some("check") => {
            let unused = load(need_file()).0.unused();
            println!("No mistakes found.");
            if !unused.is_empty() {
                println!("Not checked, because nothing uses them yet: {}", unused.join(", "));
            }
        }
        Some("add") => packages::add(&args[1..]),
        Some("remove") => packages::remove(&args[1..]),
        Some("c") => {
            let (front, program) = to_c(need_file()); // for people who work on Colibri
            print!("{front}{program}")
        }
        Some(f) if f.ends_with(".coli") => run(f, &args[1..]),
        Some(x) => stop(&format!("Error: I don't know the command {x}\n\n{HELP}")),
    }
}

fn main() {
    // deep programs need a deep stack
    let t = std::thread::Builder::new().stack_size(1 << 30).spawn(start).expect("start");
    if t.join().is_err() {
        exit(101);
    }
}
