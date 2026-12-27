//! `coli watch`: the program starts again when a file is saved, and goes on while there is a mistake.

mod limit;

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// Tests run at the same time: two of them with the same name must not share a folder.
fn number() -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    format!("{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}
struct Watch {
    dir: PathBuf,
    child: Child,
    news: Receiver<String>,
    /// What came and was not asked for yet: two pipes don't keep the order between them.
    kept: RefCell<Vec<String>>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
impl Watch {
    fn start(name: &str, files: &[(&str, &str)]) -> Watch {
        let dir = std::env::temp_dir().join(format!("colibri-watch-test-{name}-{}", number()));
        std::fs::create_dir_all(&dir).unwrap();
        for (n, t) in files {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
        c.args(["watch", "a.coli"]).current_dir(&dir).env("COLIBRI_LANG", "en").env("COLIBRI_LIVE", "1").env("COLIBRI_NO_WINDOW", "100000");
        let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (tell, news) = channel();
        let other = tell.clone();
        let (out, bad) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| drop(tell.send(l))));
        std::thread::spawn(move || BufReader::new(bad).lines().map_while(Result::ok).for_each(|l| drop(other.send(l))));
        Watch { dir, child, news, kept: Default::default() }
    }
    fn stop(&mut self) {
        #[cfg(windows)] // there, nobody can ask politely; its program ends with it, see src/together.rs
        let _ = self.child.kill();
        #[cfg(unix)]
        let _ = Command::new("kill").args(["-TERM", &self.child.id().to_string()]).stderr(Stdio::null()).status();
        let _ = self.child.wait();
    }
    /// Waits for a line, that may be there already.
    fn until(&self, line: &str) {
        let mut kept = self.kept.borrow_mut();
        if let Some(i) = kept.iter().position(|l| l == line) {
            kept.remove(i);
            return;
        }
        let end = Instant::now() + Duration::from_secs(120);
        while let Ok(l) = self.news.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if l.trim_end() == line {
                return;
            }
            kept.push(l.trim_end().into());
        }
        panic!("no `{line}`\n{}", kept.join("\n"));
    }
    /// Until nothing comes any more, before something that must say nothing.
    fn calm(&self) {
        while let Ok(l) = self.news.recv_timeout(Duration::from_millis(500)) {
            self.kept.borrow_mut().push(l.trim_end().into());
        }
    }
    fn quiet(&self) {
        let more = self.news.recv_timeout(Duration::from_millis(700));
        assert!(more.is_err(), "{more:?}");
    }
    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.dir.join(name), text).unwrap();
    }
    /// Like many editors: a new file takes the place of the old one.
    fn replace(&self, name: &str, text: &str) {
        self.write("new.tmp", text);
        std::fs::rename(self.dir.join("new.tmp"), self.dir.join(name)).unwrap();
    }
}

#[test]
fn saves_and_mistakes() {
    let _limit = limit::start();
    let program = |n: u32| format!("import tools\nprint(\"{n}\", tools.name())\nwait(100)\n");
    let w = Watch::start("saves", &[("a.coli", &program(1)), ("tools.coli", "func name()\n    return \"one\"\n")]);
    w.until("1 one");
    w.write("a.coli", &program(2));
    w.until("-- a.coli starts again");
    w.until("2 one");
    w.replace("tools.coli", "func name()\n    return \"two\"\n");
    w.until("2 two");
    // several saves in a row are one, or a few: the last one wins
    for i in 3..30 {
        w.write("a.coli", &program(i));
        std::thread::sleep(Duration::from_millis(5));
    }
    w.until("29 two");
    // a mistake is told once, and the program goes on
    w.replace("a.coli", "print(nme)\n");
    w.until("Error in a.coli, line 1: `nme` doesn't exist");
    w.until("-- the version before this mistake goes on");
    w.calm();
    w.write("a.coli", "print(nme)\n");
    w.quiet();
    w.write("a.coli", "import later\nprint(later.x())\n");
    w.until("-- the version before this mistake goes on");
    w.write("later.coli", "func x()\n    return \"here now\"\n"); // the missing file comes
    w.until("here now");
    w.until("-- finished: it starts again when you save it (Ctrl+C to stop)");
    // a comment changes nothing for a program that runs, but this one is over: saving starts it
    w.write("a.coli", "import later\nprint(later.x()) # hello\n");
    w.until("here now");
    w.until("-- finished: it starts again when you save it (Ctrl+C to stop)");
    w.write("a.coli", "print(\"go\")\nwait(100)\n");
    w.until("go");
    w.calm();
    w.write("a.coli", "# only a comment\nprint(\"go\")\nwait(100)\n");
    w.quiet(); // the same program
}
#[test]
fn files_of_the_program() {
    let _limit = limit::start();
    // a picture starts it again; what it writes itself doesn't
    let program = "write_file(\"score.txt\", \"{random(1, 1000000)}\")\nx = file_exists(\"cat.png\")\nprint(\"score.txt\", x)\nwait(100)\n";
    let w = Watch::start("files", &[("a.coli", program), ("cat.png", "1")]);
    w.until("score.txt true");
    w.calm();
    w.quiet();
    assert!(w.kept.borrow().is_empty(), "{:?}", w.kept);
    w.write("cat.png", "22");
    w.until("-- a.coli starts again");
    w.until("score.txt true");
    w.calm();
    w.quiet();
    assert!(w.kept.borrow().is_empty(), "{:?}", w.kept);
}
#[test]
fn a_window_comes_back_at_its_place() {
    let _limit = limit::start();
    let program = |color: &str| format!("import game\ngame.open(\"x\", 300, 200, resize = true)\nprint(\"{color}\")\nwhile game.running()\n    game.clear(\"{color}\")\n    wait(0.01)\n");
    let w = Watch::start("window", &[("a.coli", &program("red"))]);
    w.until("red");
    let place = std::env::temp_dir().join(format!("colibri-watch-{}", w.child.id()));
    let look = || std::fs::read_to_string(&place).unwrap_or_default();
    let wait = |old: &str| {
        let end = Instant::now() + Duration::from_secs(30);
        while (look().is_empty() || look().split(' ').next() == Some(old)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        look()
    };
    let first = wait("-");
    assert!(first.ends_with(" 0 0 300 200 300 200\n"), "{first}");
    // the user made it bigger
    let id = first.split(' ').next().unwrap().to_string();
    std::fs::write(&place, format!("{id} 0 0 500 400 300 200\n")).unwrap();
    w.write("a.coli", &program("blue"));
    w.until("blue");
    let second = wait(&id);
    assert!(second.ends_with(" 0 0 500 400 300 200\n"), "{second}");
    // a program that breaks before it has a window: the old one stays
    w.write("a.coli", "import game\nx = [1]\nprint(x[7])\ngame.open(\"x\")\n");
    w.until("-- the version before this mistake goes on");
    assert_eq!(look(), second);
}
#[test]
fn a_site() {
    let _limit = limit::start();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port(); // a free one
    let get = |path: &str| {
        for _ in 0..600 {
            if let Ok(mut c) = TcpStream::connect(("127.0.0.1", port)) {
                let _ = c.write_all(format!("GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n").as_bytes());
                let mut all = String::new();
                if c.read_to_string(&mut all).is_ok() && !all.is_empty() {
                    return all.split_once("\r\n\r\n").unwrap().1.to_string();
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("no answer");
    };
    let program = |t: &str| format!("import web\nsite = web.serve({port})\nsite.files(\".\", \"/files\")\nprint(\"{t}\")\nrepeat\n    page = site.next()\n    page.answer(\"{t}\", type = \"text/html\") if page.path == \"/\" else page.text(\"no\")\n").replace("    page.answer(\"", "    if page.path == \"/\"\n        page.answer(\"").replace(" if page.path == \"/\" else page.text(\"no\")", "\n    else\n        page.text(\"no\")");
    let w = Watch::start("site", &[("a.coli", &program("one")), ("page.html", "<p>é</p>")]);
    w.until("one");
    let one = get("/");
    assert!(one.starts_with("one<script>") && get("/files/page.html").starts_with("<p>é</p><script>"), "{one}");
    assert_eq!(get("/other"), "no");
    let id = get("/~colibri-watch");
    assert_eq!(id, get("/~colibri-watch"));
    for t in ["two", "three", "four"] {
        w.write("a.coli", &program(t));
        w.until("-- a.coli starts again");
        w.until(t);
        assert!(!w.kept.borrow().iter().any(|l| l.contains("port")), "{:?}", w.kept); // it was free at once
        assert!(get("/").starts_with(&format!("{t}<script>")));
    }
    assert_ne!(id, get("/~colibri-watch"));
}
#[cfg(unix)]
#[test]
fn stopping_stops_everything() {
    let _limit = limit::start();
    let mut w = Watch::start("stop", &[("a.coli", "print(\"go\")\nwait(1000)\n")]);
    w.until("go");
    let child = Command::new("pgrep").args(["-P", &w.child.id().to_string()]).output().unwrap().stdout;
    let child = String::from_utf8(child).unwrap().trim().to_string();
    assert!(!child.is_empty());
    w.stop();
    assert!(!Command::new("kill").args(["-0", &child]).stderr(Stdio::null()).status().unwrap().success(), "{child} still runs");
}
