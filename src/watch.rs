//! `coli watch`: starts the program again each time that one of its files is saved. While there is a
//! mistake, the last version that worked goes on.
//!
//! The dates of the files are looked at ten times per second: that costs nothing, it is the same on all
//! the systems, and it doesn't care how an editor saves (many put another file in its place).
//!
//! The program knows by COLIBRI_WATCH that it is watched. It is the name of a small file where a window
//! writes its place, so that the next one opens there (see included/game.c). A site asks its pages to
//! load themselves again (see included/web.c).

use crate::check::Checker;
use crate::gen::{walk_all, Node};
use crate::syntax::{Error, Expr, Files, Kind};
use crate::together::Together;
use crate::{check, language, stop, syntax};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant, SystemTime};

const LOOK: Duration = Duration::from_millis(100);
/// How long the old window waits for the new one.
const PATIENCE: Duration = Duration::from_secs(5);
/// More files than that are a mistake, like the folder of all the photos.
const MOST: usize = 500;

/// The user wants to stop.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// Ctrl+C stops the program, and `coli` decides what it does then.
#[cfg(unix)]
pub fn on_ctrl_c() {
    extern "C" fn stopped(_: i32) {
        STOPPED.store(true, SeqCst);
    }
    extern "C" {
        fn signal(number: i32, what: extern "C" fn(i32)) -> usize;
    }
    // SAFETY: the function only changes an atomic value
    unsafe {
        signal(2, stopped); // Ctrl+C
        signal(15, stopped); // `kill`, and the editors
    }
}
#[cfg(windows)]
pub fn on_ctrl_c() {
    extern "system" fn stopped(_: u32) -> i32 {
        STOPPED.store(true, SeqCst);
        1
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(what: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }
    // SAFETY: the same
    unsafe {
        SetConsoleCtrlHandler(stopped, 1);
    }
}

type Stamp = Option<(SystemTime, u64)>;
fn stamp(p: &Path) -> Stamp {
    let m = p.metadata().ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// One look at the program and its files.
struct Version {
    /// None: there is a mistake.
    code: Option<(String, String)>,
    hash: u64,
    window: bool,
    /// All that starts it again, and the first ones are the program.
    files: Vec<(PathBuf, Stamp)>,
    sources: usize,
    mistake: Option<Error>,
    read: Files,
    /// Somebody saved a file while we were reading.
    late: bool,
}

fn look(file: &str) -> Version {
    let mut files = Files::default();
    let result = syntax::parse(&mut files, Path::new(file)).and_then(check::check);
    let mine = |i: &usize| !files.included[*i];
    let mut paths: Vec<PathBuf> = (0..files.names.len()).filter(mine).map(|i| files.paths[i].clone()).collect();
    if paths.is_empty() {
        paths.push(file.into()); // it can't even be read
    }
    let sources = paths.len();
    let window = (0..files.names.len()).any(|i| files.included[i] && files.names[i] == "game");
    let mut v = Version { code: None, hash: 0, window, files: vec![], sources, mistake: None, read: Files::default(), late: false };
    match result {
        Ok(c) => {
            paths.extend(used(&c, Path::new(file)));
            let code = crate::program_code(&c, &files, false, false);
            let mut h = DefaultHasher::new();
            code.hash(&mut h);
            v.hash = h.finish();
            v.code = Some(code);
        }
        Err(e) => {
            // a file that is missing can come later
            let folder = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            paths.push(folder.into());
            v.mistake = Some(e);
        }
    }
    v.files = paths.into_iter().map(|p| (p.clone(), stamp(&p))).collect();
    let texts = (0..files.names.len()).filter(mine).map(|i| &files.texts[i]);
    v.late = v.files.iter().zip(texts).any(|((p, _), t)| std::fs::read(p).is_ok_and(|b| b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b) != t.as_bytes()));
    v.read = files;
    v
}

/// The pictures, the sounds, the pages... that the program names in its texts. What it writes itself is
/// not there: it would start again for ever.
fn used(c: &Checker, file: &Path) -> Vec<PathBuf> {
    let (mut names, mut written, mut writes) = (vec![], vec![], false);
    let program = c.program();
    walk_all(c, &program, &mut |_, n| {
        let Node::Expr(e) = n else { return };
        if program.included[e.at.file as usize] {
            return;
        }
        match &e.kind {
            Kind::Call(f, a) if matches!(f.as_str(), "write_file" | "append_file" | "delete_file") => match a.list.first() {
                Some(Expr { kind: Kind::Text(t), .. }) => written.push(t.clone()),
                _ => writes = true, // we don't know which one
            },
            Kind::Text(t) if !t.is_empty() && t.len() < 300 && !t.contains(['\0', '\n']) => names.push(t.clone()),
            _ => {}
        }
    });
    let ends = |p: &Path, all: &[&str]| p.extension().is_some_and(|e| all.contains(&e.to_string_lossy().to_lowercase().as_str()));
    let fine = |p: &Path| ends(p, &["png", "jpg", "jpeg", "wav"]) || (!writes && ends(p, &["html", "htm", "css", "js", "svg", "txt", "csv", "json", "md"]));
    let mut all = vec![];
    for n in names.iter().filter(|n| !written.contains(n)) {
        // the names are from the folder where the user is, and some people start a program from another one
        let path = [PathBuf::from(n), file.parent().unwrap_or(Path::new("")).join(n)].into_iter().find(|p| p.exists());
        match path {
            Some(p) if p.is_file() && fine(&p) => all.push(p),
            Some(p) if p.is_dir() && Path::new(n).components().all(|c| matches!(c, std::path::Component::Normal(_))) => inside(&p, &fine, &mut all),
            _ => {}
        }
    }
    all.sort();
    all.dedup();
    all.truncate(MOST);
    all
}
fn inside(folder: &Path, fine: &dyn Fn(&Path) -> bool, all: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let p = f.path();
        if all.len() >= MOST {
            return;
        }
        match f.file_type() {
            Ok(t) if t.is_dir() && !f.file_name().to_string_lossy().starts_with('.') => inside(&p, fine, all),
            Ok(t) if t.is_file() && fine(&p) => all.push(p),
            _ => {}
        }
    }
}

fn say(text: &str) {
    use std::io::IsTerminal;
    let text = language::say(text);
    if std::io::stderr().is_terminal() {
        std::eprintln!("\x1b[36m-- {text}\x1b[0m");
    } else {
        std::eprintln!("-- {text}");
    }
}
fn end(child: &mut Option<(Child, Together)>) {
    if let Some((mut c, _job)) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}
fn failed(child: &mut Option<(Child, Together)>) -> bool {
    child.as_mut().is_some_and(|(c, _)| matches!(c.try_wait(), Ok(Some(s)) if !s.success()))
}
fn finished(child: &mut Option<(Child, Together)>) -> bool {
    child.as_mut().is_none_or(|(c, _)| !matches!(c.try_wait(), Ok(None)))
}

pub fn start(file: &str, args: &[String]) -> ! {
    on_ctrl_c();
    let place = std::env::temp_dir().join(format!("colibri-watch-{}", std::process::id()));
    let _ = std::fs::remove_file(&place);
    let mut running: Option<(Child, Together)> = None;
    let mut told = false; // that the program is finished
    let mut version = look(file);
    let mut current = 0; // the hash of the version that runs
    let mut asset = false;
    let mut shown = String::new();
    loop {
        if let Some(e) = version.mistake.take() {
            let this = format!("{}:{}: {}", e.file, e.line, e.msg);
            if this != shown {
                crate::print_error(&version.read, &e);
                shown = this;
                if !finished(&mut running) {
                    say("the version before this mistake goes on");
                }
            }
        } else if let Some(code) = version.code.take() {
            let over = finished(&mut running);
            if over || asset || version.hash != current {
                let exe = crate::made(&code).0;
                if running.is_some() {
                    say(&format!("{file} starts again"));
                }
                current = version.hash;
                if !version.window || over {
                    end(&mut running); // first, because a site needs its port
                }
                let mut c = Command::new(&exe);
                let new = c.args(args).env("COLIBRI_WATCH", &place).spawn();
                let new = new.unwrap_or_else(|e| stop(&format!("Error: can't start the program ({e})")));
                let job = Together::new(&new);
                let mut new = Some((new, job));
                if running.is_some() {
                    // no hole between the two windows
                    let id = new.as_ref().map_or(0, |c| c.0.id()).to_string();
                    let until = Instant::now() + PATIENCE;
                    while Instant::now() < until && !STOPPED.load(SeqCst) && !finished(&mut new) {
                        if std::fs::read_to_string(&place).is_ok_and(|t| t.split(' ').next() == Some(&id)) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
                if running.is_some() && failed(&mut new) {
                    say("the version before this mistake goes on");
                } else {
                    end(&mut running);
                    running = new;
                    told = false;
                }
            } else if !shown.is_empty() {
                say("no more mistake");
            }
            shown.clear();
        }
        // wait for a change
        loop {
            if STOPPED.load(SeqCst) {
                end(&mut running);
                let _ = std::fs::remove_file(&place);
                std::process::exit(130);
            }
            if !told && running.is_some() && finished(&mut running) {
                told = true;
                say("finished: it starts again when you save it (Ctrl+C to stop)");
            }
            let changed: Vec<usize> = (0..version.files.len()).filter(|i| stamp(&version.files[*i].0) != version.files[*i].1).collect();
            if !changed.is_empty() || version.late {
                asset = changed.iter().any(|i| *i >= version.sources);
                break;
            }
            std::thread::sleep(LOOK);
        }
        // several saves in a row are one, and an editor may be putting the new file in its place
        let now = |v: &Version| v.files.iter().map(|f| stamp(&f.0)).collect::<Vec<_>>();
        let (mut before, until) = (now(&version), Instant::now() + Duration::from_secs(1));
        loop {
            std::thread::sleep(Duration::from_millis(30));
            let after = now(&version);
            if after == before && (after[..version.sources].iter().all(|s| s.is_some()) || Instant::now() > until) {
                break;
            }
            before = after;
        }
        asset &= shown.is_empty(); // else it was the folder, see `look`
        version = look(file);
    }
}
