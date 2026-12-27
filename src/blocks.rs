//! `coli blocks`: Blockibri on this computer. A small web server for one page (the folder `blocks`),
//! that really runs, saves and builds the programs of the folder where it was started.
//! Only this computer can reach it, and only with the secret that is in its address: another web
//! page can't use it. The browser gets this address in a way that the other users of the computer don't
//! see, or their questions are refused (see `open` and `stranger`). It stops by itself when its page is closed.

use crate::{check, language, stop, syntax, tidy, trace, tree};
use std::hash::{BuildHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

macro_rules! page {
    ($($name:literal)*) => { &[$(($name, include_bytes!(concat!("../blocks/", $name)))),*] };
}
/// The page. A test checks that no file is missing.
const PAGE: &[(&str, &[u8])] = page!(
    "index.html" "style.css"
    "js/main.js" "js/actions.js" "js/engine.js" "js/model.js" "js/catalog.js" "js/draw.js" "js/drag.js" "js/edit.js" "js/keys.js"
    "js/palette.js" "js/text.js" "js/run.js" "js/stage.js" "js/projects.js" "js/steps.js" "js/tour.js" "js/ui.js"
    "words/en.js" "words/fr.js"
    "start/en/hello.coli" "start/en/guess.coli" "start/en/flower.coli" "start/en/fruits.coli"
    "start/en/race.coli" "start/en/quiz.coli" "start/en/calculator.coli" "start/en/music.coli"
    "start/fr/hello.coli" "start/fr/guess.coli" "start/fr/flower.coli" "start/fr/fruits.coli"
    "start/fr/race.coli" "start/fr/quiz.coli" "start/fr/calculator.coli" "start/fr/music.coli"
);

const BIRD: &[u8] = include_bytes!("../editors/vscode/icon.svg");

/// How long it waits for a page: the first time, and after the last one was closed.
const PATIENCE: (u64, u64) = (120, 20);
const BIGGEST: usize = 8 << 20;

/// The program that the page wants to run: it may be newer than the file, or not saved yet.
static TEXT: OnceLock<(PathBuf, String)> = OnceLock::new();
pub fn unsaved() -> Option<(PathBuf, String)> {
    TEXT.get().cloned()
}

struct Running {
    child: Child,
    input: Option<ChildStdin>,
}
struct Server {
    host: [String; 2],
    secret: String,
    /// the program opened at the start
    first: String,
    pages: AtomicUsize,
    visits: AtomicUsize,
    last_seen: Mutex<Instant>,
    running: Mutex<Option<Arc<Mutex<Running>>>>,
}

pub fn start(args: &[String]) {
    if let [go, text, name] = args {
        if go == "--go" {
            // the server starts itself again: a program that stops can't stop the server
            let text = std::fs::read_to_string(text).unwrap_or_else(|e| stop(&format!("Error: can't read the program ({e})")));
            let _ = TEXT.set((PathBuf::from(name), text));
            crate::run(name, &[]);
        }
    }
    if let [go, name] = args {
        if go == "--steps" {
            return steps(name);
        }
    }
    let quiet = args.iter().any(|a| a == "--no-browser");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--no-browser").collect();
    if let Some(o) = files.iter().find(|a| a.starts_with('-')) {
        stop(&format!("Error: I don't know the option {o}\nHint: coli blocks game.coli"));
    }
    let mut first = String::new();
    if let Some(f) = files.first() {
        let path = Path::new(f);
        let (folder, name) = if path.is_dir() { (path, "".into()) } else { (path.parent().unwrap_or(Path::new("")), path.file_name().unwrap_or_default().to_string_lossy()) };
        if !name.is_empty() {
            first = if name.ends_with(".coli") { name.to_string() } else { format!("{name}.coli") };
            if !good_name(&first) {
                stop(&format!("Error: `{name}` can't be the name of a program\nHint: use letters, digits, - and _, for example: coli blocks game.coli"));
            }
        }
        if !folder.as_os_str().is_empty() {
            if let Err(e) = std::env::set_current_dir(folder) {
                stop(&format!("Error: can't open the folder {} ({e})", folder.display()));
            }
        }
    }
    // always the same places if possible: the browser keeps what was not saved for each place
    let door = (4850..4860).chain([0]).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok());
    let door = door.unwrap_or_else(|| stop("Error: this computer doesn't let me open a page for the blocks"));
    let port = door.local_addr().map_or(0, |a| a.port());
    let s = Arc::new(Server {
        host: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        secret: secret(),
        first,
        pages: AtomicUsize::new(0),
        visits: AtomicUsize::new(0),
        last_seen: Mutex::new(Instant::now() + Duration::from_secs(PATIENCE.0 - PATIENCE.1)),
        running: Mutex::new(None),
    });
    let address = format!("http://{}/{}/blocks/", s.host[0], s.secret);
    println!("Blockibri: {address}\nIt stops by itself when you close the page.");
    let _ = std::io::stdout().flush();
    if !quiet {
        open(&address);
    }
    let watch = s.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        if watch.pages.load(SeqCst) == 0 && Instant::now().saturating_duration_since(*watch.last_seen.lock().unwrap()).as_secs() >= PATIENCE.1 {
            watch.stop_program();
            std::process::exit(0);
        }
    });
    for c in door.incoming().flatten() {
        if s.visits.load(SeqCst) >= 64 {
            continue; // a page never needs so many
        }
        s.visits.fetch_add(1, SeqCst);
        let mine = s.clone();
        // the parser needs room for deep programs
        let made = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
            let _ = mine.answer(c);
            mine.visits.fetch_sub(1, SeqCst);
        });
        if made.is_err() {
            s.visits.fetch_sub(1, SeqCst);
        }
    }
}

/// 128 bits that nobody can guess: Rust asks them to the system to protect its tables.
fn secret() -> String {
    let keys = std::collections::hash_map::RandomState::new();
    (0..2u8).map(|i| format!("{:016x}", keys.hash_one(i))).collect()
}

/// All the users of a Mac or a Linux can see the words given to a program, and the secret is in the address.
/// So on a Mac it goes another way; on Linux `stranger` refuses the others; Windows hides these words.
fn open(address: &str) {
    let mut c = if cfg!(target_os = "macos") {
        Command::new("/usr/bin/osascript")
    } else if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", address]);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(address);
        c
    };
    let started = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let done = started.and_then(|mut c| {
        let mut input = c.stdin.take().unwrap(); // closed at the end: nothing more comes
        if cfg!(target_os = "macos") { input.write_all(format!("open location \"{address}\"\n").as_bytes()) } else { Ok(()) }
    });
    if done.is_err() {
        println!("Open this address in your browser.");
    }
}

/// Is it somebody else of this computer? Linux says who has each connection in /proc/net/tcp:
/// "1: 0100007F:9C40 0100007F:12F2 01 00000000:00000000 00:00000000 00000000 1000 ...", with the ports in
/// base 16, 01 for a connection that both sides hold, and the number of the user. 0 is the system, that
/// brings the questions of the browser of Windows to a Linux inside it.
#[cfg(any(test, target_os = "linux"))]
fn stranger(table: &str, from: u16, to: u16, me: u32) -> bool {
    let port = |t: &str| t.rsplit_once(':').and_then(|(_, p)| u16::from_str_radix(p, 16).ok());
    let rows = || table.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|r| r.len() > 7);
    let known = rows().any(|r| port(r[1]) == Some(to) && r[3] == "0A"); // our own door: else this system doesn't tell
    let fine = |r: Vec<&str>| (port(r[1]), port(r[2]), r[3]) == (Some(from), Some(to), "01") && r[7].parse().is_ok_and(|u: u32| u == me || u == 0);
    known && !rows().any(fine) // who has already left is not there: a browser waits for the answer
}
#[cfg(target_os = "linux")]
fn from_stranger(c: &TcpStream) -> bool {
    use std::os::unix::fs::MetadataExt;
    let table = |n: &str| std::fs::read_to_string(n).unwrap_or_default();
    let (Ok(from), Ok(to), Ok(me)) = (c.peer_addr(), c.local_addr(), std::fs::metadata("/proc/self")) else { return false };
    stranger(&(table("/proc/net/tcp") + &table("/proc/net/tcp6")), from.port(), to.port(), me.uid())
}
#[cfg(not(target_os = "linux"))]
fn from_stranger(_: &TcpStream) -> bool {
    false
}

/// Only a file of this folder, never a hidden one or a path.
fn good_name(n: &str) -> bool {
    let base = n.strip_suffix(".coli").unwrap_or("");
    let taken = ["con", "nul", "prn", "aux"].contains(&base.to_lowercase().as_str()); // by Windows
    !base.is_empty() && !taken && n.len() < 120 && !n.starts_with(['.', ' ', '-']) && !base.ends_with(' ') && !n.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}
fn bad_name(n: &str) -> String {
    format!("`{n}` can't be the name of a program")
}
/// A link could lead out of the folder.
fn inside(name: &str) -> bool {
    let here = std::env::current_dir().and_then(|d| d.canonicalize());
    match (here, Path::new(name).canonicalize()) {
        (Ok(here), Ok(real)) => real.parent() == Some(&here),
        (_, Err(e)) => e.kind() == std::io::ErrorKind::NotFound && !Path::new(name).is_symlink(),
        _ => false,
    }
}
fn read(name: &str) -> Result<String, String> {
    if !good_name(name) || !inside(name) {
        return Err(format!("{name} is not a program of this folder"));
    }
    let bytes = std::fs::read(name).map_err(|e| format!("can't read {name} ({e})"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{name} is not a text file (save it as UTF-8)"))?;
    Ok(text.strip_prefix('\u{feff}').map_or(text.clone(), |t| t.to_string()))
}
/// To know if somebody else changed the file.
fn stamp(text: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}
fn save(name: &str, was: &str, text: &str) -> Result<String, String> {
    if !good_name(name) || !inside(name) {
        return Err(bad_name(name));
    }
    let there = Path::new(name).exists();
    if there && was != "any" && read(name).map(|t| stamp(&t)) != Ok(was.into()) {
        return Ok("{\"changed\":true}".into());
    }
    let done = if there { tidy::replace(Path::new(name), text) } else { std::fs::write(name, text) };
    done.map_err(|e| format!("can't write {name} ({e})"))?;
    Ok(format!("{{\"stamp\":\"{}\"}}", stamp(text)))
}

/// {"a": "x", "b": "y"}
fn json(parts: &[(&str, &str)]) -> String {
    let mut out = String::from("{");
    for (i, (name, value)) in parts.iter().enumerate() {
        out += if i > 0 { "," } else { "" };
        tree::quote(name, &mut out);
        out.push(':');
        tree::quote(value, &mut out);
    }
    out + "}"
}

struct Ask {
    path: String,
    values: Vec<(String, String)>,
    body: Vec<u8>,
}
impl Ask {
    fn get(&self, name: &str) -> &str {
        self.values.iter().find(|v| v.0 == name).map_or("", |v| &v.1)
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn decode(t: &str) -> String {
    let (b, mut out, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(code.unwrap_or(if b[i] == b'+' { b' ' } else { b[i] })); // a browser writes a space as a +
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

const RULES: &str = "Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\
    Content-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\nConnection: close\r\n";

fn send(c: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    c.write_all(format!("HTTP/1.1 {status} \r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{RULES}\r\n", body.len()).as_bytes())?;
    c.write_all(body)
}
/// An answer that goes on while things happen, one line of JSON for each.
fn begin(c: &mut TcpStream) -> std::io::Result<()> {
    c.write_all(format!("HTTP/1.1 200 \r\nContent-Type: application/x-ndjson\r\n{RULES}\r\n").as_bytes())
}

impl Server {
    /// Reads a request and refuses all that doesn't come from our page.
    fn read(&self, c: &TcpStream) -> std::io::Result<Result<Ask, &'static str>> {
        c.set_read_timeout(Some(Duration::from_secs(10)))?;
        c.set_nodelay(true)?;
        let mut r = BufReader::new(c);
        let mut head = vec![];
        loop {
            let mut line = String::new();
            let n = (&mut r).take(16_000).read_line(&mut line)?;
            if n == 0 || head.len() > 100 {
                return Ok(Err("400"));
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            head.push(line.to_string());
        }
        let header = |name: &str| {
            let find = |l: &&String| l.split_once(':').is_some_and(|(n, _)| n.eq_ignore_ascii_case(name));
            head.iter().skip(1).find(find).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string())
        };
        let first = head.first().cloned().unwrap_or_default();
        let mut words = first.split(' ');
        let (method, place) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let host = header("Host").unwrap_or_default();
        let ours = !from_stranger(c) && self.host.contains(&host) && header("Origin").is_none_or(|o| o == format!("http://{host}"));
        let (place, query) = place.split_once('?').unwrap_or((place, ""));
        let path = place.strip_prefix('/').and_then(|p| p.strip_prefix(&self.secret)).and_then(|p| p.strip_prefix('/'));
        let (Some(path), true) = (path, ours) else { return Ok(Err("403")) };
        // only what changes nothing can be asked with a simple address
        let reads = matches!(path, "api/alive" | "api/files" | "api/file") || !path.starts_with("api/");
        if method != if reads { "GET" } else { "POST" } {
            return Ok(Err("405"));
        }
        let size = header("Content-Length").and_then(|n| n.parse().ok()).unwrap_or(0);
        if size > BIGGEST {
            return Ok(Err("413"));
        }
        let mut body = vec![0; size];
        r.read_exact(&mut body)?;
        let values = query.split('&').filter_map(|v| v.split_once('=')).map(|(n, v)| (n.into(), decode(v))).collect();
        Ok(Ok(Ask { path: path.into(), values, body }))
    }

    fn answer(&self, mut c: TcpStream) -> std::io::Result<()> {
        let ask = match self.read(&c)? {
            Ok(a) => a,
            Err(status) => return send(&mut c, status, "text/plain", status.as_bytes()),
        };
        let name = ask.get("name");
        // the page has its own language, that can change
        let chosen = language::named(ask.get("language"));
        let say = |t: &str| chosen.as_ref().map_or(t.to_string(), |l| l.say(t));
        let result = match ask.path.as_str() {
            "api/alive" => return self.alive(c),
            "api/run" | "api/build" => return self.run(c, &ask, &say),
            "api/stop" => {
                self.stop_program();
                Ok("{}".into())
            }
            "api/type" => {
                self.type_in(&ask.body);
                Ok("{}".into())
            }
            "api/files" => Ok(self.files()),
            "api/file" => read(name).map(|t| json(&[("text", &t), ("stamp", &stamp(&t))])),
            "api/save" => save(name, ask.get("was"), &ask.text()),
            "api/read" => Ok(tree::read_page(&ask.text(), &say)),
            "api/write" => tree::write(&ask.text()),
            "api/steps" => self.steps(name, &ask),
            "api/check" => Ok(check_text(name, ask.text(), &say)),
            path => return page(&mut c, path),
        };
        let out = result.unwrap_or_else(|e| json(&[("error", &say(&e))]));
        send(&mut c, "200", "application/json", out.as_bytes())
    }

    /// Some steps of a program (see trace.rs), from another process: a program can go wrong in many ways.
    fn steps(&self, name: &str, ask: &Ask) -> Result<String, String> {
        if !good_name(name) {
            return Err(bad_name(name));
        }
        let start = |e: std::io::Error| format!("can't start the program ({e})");
        let mut cmd = Command::new(std::env::current_exe().map_err(start)?);
        cmd.args(["blocks", "--steps", name]);
        if !ask.get("language").is_empty() {
            cmd.env("COLIBRI_LANG", ask.get("language"));
        }
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(start)?;
        let mut input = child.stdin.take().unwrap();
        let _ = input.write_all(&ask.body);
        drop(input);
        let out = child.wait_with_output().map_err(start)?;
        if out.stdout.is_empty() {
            return Ok("{\"crashed\":true}".into()); // it needs too much memory, or it is a mistake of ours
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn files(&self) -> String {
        let mut programs = vec![];
        let mut others = vec![];
        for f in std::fs::read_dir(".").into_iter().flatten().flatten().take(5000) {
            let n = f.file_name().to_string_lossy().into_owned();
            if good_name(&n) && inside(&n) {
                programs.push(n);
            } else if !n.starts_with('.') && [".png", ".jpg", ".jpeg", ".wav"].iter().any(|e| n.to_lowercase().ends_with(e)) {
                others.push(n);
            }
        }
        programs.sort();
        others.sort();
        let list = |v: &[String]| {
            let mut out = String::from("[");
            for (i, n) in v.iter().enumerate() {
                out += if i > 0 { "," } else { "" };
                tree::quote(n, &mut out);
            }
            out + "]"
        };
        let here = std::env::current_dir().unwrap_or_default();
        let folder = here.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let about = json(&[("folder", &folder), ("place", &stamp(&here.to_string_lossy())), ("first", &self.first)]);
        format!("{},\"programs\":{},\"others\":{}}}", about.trim_end_matches('}'), list(&programs), list(&others))
    }

    /// The page keeps this open as long as it exists.
    fn alive(&self, mut c: TcpStream) -> std::io::Result<()> {
        begin(&mut c)?;
        self.pages.fetch_add(1, SeqCst);
        while c.write_all(b"\n").is_ok() {
            std::thread::sleep(Duration::from_secs(1));
        }
        *self.last_seen.lock().unwrap() = Instant::now();
        self.pages.fetch_sub(1, SeqCst);
        Ok(())
    }

    fn stop_program(&self) {
        if let Some(r) = self.running.lock().unwrap().take() {
            kill(&mut r.lock().unwrap().child);
        }
    }
    fn type_in(&self, bytes: &[u8]) {
        let input = self.running.lock().unwrap().as_ref().and_then(|r| r.lock().unwrap().input.take());
        let Some(mut input) = input else { return };
        let _ = input.write_all(bytes).and_then(|_| input.flush());
        if let Some(r) = self.running.lock().unwrap().as_ref() {
            r.lock().unwrap().input = Some(input);
        }
    }

    /// Runs or builds, and sends what is shown while it happens.
    fn run(&self, mut c: TcpStream, ask: &Ask, say: &dyn Fn(&str) -> String) -> std::io::Result<()> {
        self.stop_program();
        let name = ask.get("name");
        let no = |c: &mut TcpStream, e: String| send(c, "200", "application/json", json(&[("error", &say(&e))]).as_bytes());
        if !good_name(name) {
            return no(&mut c, bad_name(name));
        }
        let temp = std::env::temp_dir().join(format!("blockibri-{}-{}.coli", &self.secret[..8], stamp(&format!("{:?}", Instant::now()))));
        let mut cmd = Command::new(std::env::current_exe()?);
        if ask.path == "api/build" {
            cmd.args(["build", name]);
        } else {
            std::fs::write(&temp, &ask.body)?;
            cmd.args(["blocks", "--go"]).arg(&temp).arg(name);
        }
        cmd.env("COLIBRI_LIVE", "1");
        if !ask.get("language").is_empty() {
            cmd.env("COLIBRI_LANG", ask.get("language"));
        }
        let (shown, ours) = std::io::pipe()?;
        let made = cmd.stdin(Stdio::piped()).stdout(ours.try_clone()?).stderr(Stdio::piped()).spawn();
        drop(cmd); // it holds the pipe too, that would never end
        let mut child = match made {
            Ok(c) => c,
            Err(e) => return no(&mut c, format!("can't start the program ({e})")),
        };
        let (tell, news) = mpsc::sync_channel(16);
        listen(shown, ours, child.stderr.take().unwrap(), &self.secret, tell);
        let input = child.stdin.take();
        let mine = Arc::new(Mutex::new(Running { child, input }));
        *self.running.lock().unwrap() = Some(mine.clone());
        begin(&mut c)?;
        let sent = loop {
            let line = match news.recv_timeout(Duration::from_secs(1)) {
                Ok((kind, bytes)) => json(&[(kind, &String::from_utf8_lossy(&bytes))]),
                Err(mpsc::RecvTimeoutError::Timeout) => String::new(), // is the page still there?
                Err(_) => break Ok(()),
            };
            if let Err(e) = c.write_all((line + "\n").as_bytes()) {
                kill(&mut mine.lock().unwrap().child);
                break Err(e);
            }
        };
        let code = loop {
            if let Ok(Some(s)) = mine.lock().unwrap().child.try_wait() {
                break s.code().unwrap_or(-1);
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let _ = std::fs::remove_file(&temp);
        let mut now = self.running.lock().unwrap();
        if now.as_ref().is_some_and(|r| Arc::ptr_eq(r, &mine)) {
            *now = None;
        }
        drop(now);
        sent?;
        c.write_all(format!("{{\"end\":{code}}}\n").as_bytes())
    }
}

fn kill(child: &mut Child) {
    // there, the program is a child of our child
    #[cfg(windows)]
    let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = child.kill();
}

/// Sends what a program shows and its mistakes, in the order that it wrote them. They come by two
/// pipes, but when a mistake is there, all that was shown before is already in the first one: we add
/// a mark after it, that nobody can guess, and the mistake is sent when the mark comes out.
fn listen(mut shown: PipeReader, mut ours: PipeWriter, mut wrong: impl Read + Send + 'static, secret: &str, to: mpsc::SyncSender<(&'static str, Vec<u8>)>) {
    let mark = [b"\xff", secret.as_bytes()].concat(); // this byte is never in a text
    let (tell, told) = mpsc::sync_channel(16);
    let same = mark.clone();
    std::thread::spawn(move || {
        let (mut kept, mut room) = (vec![], [0; 8192]);
        while let Ok(n) = wrong.read(&mut room) {
            kept.extend_from_slice(&room[..n]);
            let text = letters(&mut kept, n == 0);
            if !text.is_empty() && (tell.send(text).is_err() || ours.write_all(&same).is_err()) || n == 0 {
                break; // and the first pipe can end, because `ours` goes away
            }
        }
    });
    std::thread::spawn(move || {
        let (mut kept, mut room) = (vec![], [0; 8192]);
        while let Ok(n) = shown.read(&mut room) {
            kept.extend_from_slice(&room[..n]);
            loop {
                // the mark, or its start when the rest was not read yet
                let place = (0..kept.len()).find(|i| kept[*i] == mark[0] && mark.starts_with(&kept[*i..kept.len().min(i + mark.len())]));
                if let Some(i) = place.filter(|i| i + mark.len() <= kept.len()) {
                    let before: Vec<u8> = kept.drain(..i + mark.len()).take(i).collect();
                    let Ok(mistake) = told.recv() else { return };
                    if !before.is_empty() && to.send(("out", before)).is_err() || to.send(("bad", mistake)).is_err() {
                        return;
                    }
                    continue;
                }
                let later = kept.split_off(place.unwrap_or(kept.len()));
                let text = letters(&mut kept, n == 0);
                kept.extend(later);
                if !text.is_empty() && to.send(("out", text)).is_err() || n == 0 {
                    return;
                }
                break;
            }
        }
    });
}
/// Takes what can be sent: not the start of a letter, except at the `end`.
fn letters(kept: &mut Vec<u8>, end: bool) -> Vec<u8> {
    let whole = match std::str::from_utf8(kept) {
        Err(e) if e.error_len().is_none() && !end => e.valid_up_to(),
        _ => kept.len(),
    };
    let rest = kept.split_off(whole);
    std::mem::replace(kept, rest)
}

fn steps(name: &str) {
    let all = std::io::read_to_string(std::io::stdin()).unwrap_or_default();
    let Some((wanted, text)) = trace::Wanted::read(&all) else { return };
    let path = PathBuf::from(name);
    let mut files = syntax::Files::default();
    files.ready.push((path.canonicalize().unwrap_or(path), text));
    let out = match syntax::parse(&mut files, Path::new(name)).and_then(check::check) {
        Ok(c) => trace::trace(&c, wanted, crate::step::disk, Some(crate::step::deepest())),
        Err(e) => tree::mistake(&files, &e, &language::say),
    };
    print!("{out}");
}
fn check_text(name: &str, text: String, say: &dyn Fn(&str) -> String) -> String {
    let name = if good_name(name) { name } else { "program.coli" };
    let path = PathBuf::from(name);
    let mut files = syntax::Files::default();
    files.ready.push((path.canonicalize().unwrap_or(path), text));
    match syntax::parse(&mut files, Path::new(name)).and_then(check::check) {
        Ok(_) => "{}".into(),
        Err(e) => tree::mistake(&files, &e, say),
    }
}

fn page(c: &mut TcpStream, path: &str) -> std::io::Result<()> {
    if path == "icon.svg" {
        return send(c, "200", "image/svg+xml", BIRD);
    }
    let name = path.strip_prefix("blocks/").map(|p| if p.is_empty() { "index.html" } else { p });
    let Some((name, bytes)) = PAGE.iter().find(|f| Some(f.0) == name) else {
        return send(c, "404", "text/plain", b"404");
    };
    let kind = match name.rsplit('.').next().unwrap() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        _ => "text/plain; charset=utf-8",
    };
    if *name == "index.html" {
        let text = String::from_utf8_lossy(bytes).replace("data-place=\"web\"", &format!("data-place=\"computer\" data-language=\"{}\"", language::current()));
        return send(c, "200", kind, text.as_bytes());
    }
    send(c, "200", kind, bytes)
}

#[test]
fn the_other_users_of_a_linux_are_refused() {
    let row = |from: &str, to: &str, state: &str, user: u32| ["1:", &format!("0100007F:{from}"), &format!("0100007F:{to}"), state, "0:0", "0:0", "0", &user.to_string(), "0"].join(" ") + "\n";
    let door = row("12F2", "0000", "0A", 1000);
    let mine = door + &row("12F2", "9C40", "01", 1000); // and our side of the connection
    let asks = |line: &str| stranger(&(mine.clone() + line), 0x9C40, 0x12F2, 1000);
    assert!(!asks(&row("9C40", "12F2", "01", 1000)) && !asks(&row("9C40", "12F2", "01", 0)));
    assert!(asks(&row("9C40", "12F2", "01", 1001)));
    assert!(asks(&row("9C41", "12F2", "01", 1000)) && asks("")); // somebody else is not enough
    assert!(asks(&row("9C40", "12F2", "06", 0))); // it left at once: Linux has forgotten who it was
    assert!(!stranger("", 0x9C40, 0x12F2, 1000) && !stranger(&row("0016", "0000", "0A", 0), 0x9C40, 0x12F2, 1000)); // this system says nothing
}
