//! `coli blocks`: its small server only answers to its own page, and really runs programs. Then what
//! the page needs: its files, its words in each language, its ready projects.

mod limit;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}
fn text(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap().replace("\r\n", "\n")
}
fn files(dir: &str) -> Vec<String> {
    let mut out = vec![];
    for f in std::fs::read_dir(root().join(dir)).unwrap().flatten() {
        let name = format!("{dir}/{}", f.file_name().to_string_lossy());
        match f.path().is_dir() {
            true => out.extend(files(&name)),
            false if name.contains("/.") => {} // the Mac leaves some
            false => out.push(name),
        }
    }
    out
}

struct Blocks {
    child: Child,
    dir: PathBuf,
    host: String,
    /// "/secret/"
    base: String,
}
impl Drop for Blocks {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
impl Blocks {
    fn start(name: &str) -> Blocks {
        Blocks::start_in(name, "en")
    }
    fn start_in(name: &str, language: &str) -> Blocks {
        let dir = std::env::temp_dir().join(format!("colibri-blocks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in")).unwrap();
        std::fs::write(dir.join("secret.coli"), "print(1)\n").unwrap();
        std::fs::write(dir.join("in/first.coli"), "print(\"first\")\n").unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
        c.args(["blocks", "in/first.coli", "--no-browser"]).env("COLIBRI_LANG", language).env("LC_ALL", "fr_FR.UTF-8").env("COLIBRI_NO_WINDOW", "3").current_dir(&dir);
        let mut child = c.stdout(Stdio::piped()).stdin(Stdio::null()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
        let address = line.trim().strip_prefix("Blockibri: http://").unwrap_or_else(|| panic!("{line}"));
        let (host, path) = address.split_once('/').unwrap();
        let base = format!("/{}", path.strip_suffix("blocks/").unwrap());
        assert!(base.len() > 32, "{address}");
        Blocks { host: host.into(), base, child, dir }
    }
    fn send(&self, first: &str, headers: &str, body: &str) -> TcpStream {
        let mut c = TcpStream::connect(&self.host).unwrap();
        c.set_read_timeout(Some(std::time::Duration::from_secs(120))).unwrap();
        c.write_all(format!("{first} HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
        c
    }
    fn raw(&self, first: &str, headers: &str, body: &str) -> (String, Vec<u8>) {
        let mut all = vec![];
        self.send(first, headers, body).read_to_end(&mut all).unwrap();
        let end = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8(all[..end].to_vec()).unwrap(), all[end + 4..].to_vec())
    }
    fn code(&self, first: &str, headers: &str) -> String {
        self.raw(first, headers, "").0.split(' ').nth(1).unwrap().into()
    }
    fn get(&self, path: &str) -> Vec<u8> {
        self.raw(&format!("GET {}{path}", self.base), &format!("Host: {}\r\n", self.host), "").1
    }
    fn post(&self, path: &str, body: &str) -> String {
        String::from_utf8(self.raw(&format!("POST {}{path}", self.base), &format!("Host: {}\r\n", self.host), body).1).unwrap()
    }
}

#[test]
fn only_its_own_page_can_use_it() {
    let _limit = limit::start();
    let b = Blocks::start("rules");
    let (host, page) = (format!("Host: {}\r\n", b.host), format!("GET {}blocks/", b.base));
    assert_eq!(b.code(&page, &host), "200");
    assert_eq!(b.code(&page, &format!("Host: localhost:{}\r\n", b.host.split(':').nth(1).unwrap())), "200");
    for (first, headers) in [
        ("GET /blocks/".to_string(), host.clone()),
        (format!("GET /{}/blocks/", "0".repeat(32)), host.clone()),
        (format!("GET {}", &b.base[..b.base.len() - 2]), host.clone()),
        (page.clone(), String::new()),
        (page.clone(), "Host: evil.example\r\n".into()),
        (page.clone(), format!("{host}Origin: https://evil.example\r\n")),
        (format!("POST {}api/run?name=a.coli", b.base), format!("{host}Origin: null\r\n")),
    ] {
        assert_eq!(b.code(&first, &headers), "403", "{first} {headers}");
    }
    // what changes something can't be a simple address
    for what in ["save?name=a.coli", "run?name=a.coli", "stop", "build?name=first.coli"] {
        assert_eq!(b.code(&format!("GET {}api/{what}", b.base), &host), "405");
    }
    assert_eq!(b.code(&format!("GET {}blocks/../Cargo.toml", b.base), &host), "404");
    let huge = b.send(&format!("POST {}api/read", b.base), &format!("{host}Content-Length: 99999999999\r\n"), "");
    let mut all = String::new();
    let _ = BufReader::new(huge).read_line(&mut all);
    assert!(all.starts_with("HTTP/1.1 413"), "{all}");

    // only the programs of the folder
    for name in ["../secret.coli", "..%2Fsecret.coli", "%2Fetc%2Fpasswd", ".hidden.coli", "a.txt", "C:%5Ca.coli", "a%0A.coli", "nul.coli", ""] {
        assert!(b.get(&format!("api/file?name={name}")).starts_with(b"{\"error\":"), "{name}");
        assert!(b.post(&format!("api/save?name={name}"), "x = 1\n").starts_with("{\"error\":"), "{name}");
        assert!(b.post(&format!("api/run?name={name}"), "print(1)\n").starts_with("{\"error\":"), "{name}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("../secret.coli", b.dir.join("in/link.coli")).unwrap();
        assert!(b.get("api/file?name=link.coli").starts_with(b"{\"error\":"));
        assert!(b.post("api/save?name=link.coli&was=any", "x = 1\n").starts_with("{\"error\":"));
    }
    assert_eq!(std::fs::read_to_string(b.dir.join("secret.coli")).unwrap(), "print(1)\n");
}

#[test]
fn it_saves_and_runs() {
    let _limit = limit::start();
    let b = Blocks::start("run");
    let list = String::from_utf8(b.get("api/files")).unwrap();
    assert!(list.starts_with("{\"folder\":\"in\",") && list.contains("\"first\":\"first.coli\"") && list.ends_with("\"programs\":[\"first.coli\"],\"others\":[]}"), "{list}");

    // a file that somebody else changed is not lost
    let stamp = |s: &str| s.rsplit("\"stamp\":\"").next().unwrap().split('"').next().unwrap().to_string();
    let was = stamp(&String::from_utf8(b.get("api/file?name=first.coli")).unwrap());
    let now = stamp(&b.post(&format!("api/save?name=first.coli&was={was}"), "print(2)\n"));
    assert_eq!(std::fs::read_to_string(b.dir.join("in/first.coli")).unwrap(), "print(2)\n");
    std::fs::write(b.dir.join("in/first.coli"), "print(3)\n").unwrap();
    assert_eq!(b.post(&format!("api/save?name=first.coli&was={now}"), "print(4)\n"), "{\"changed\":true}");
    assert_eq!(std::fs::read_to_string(b.dir.join("in/first.coli")).unwrap(), "print(3)\n");
    assert!(b.post("api/save?name=first.coli&was=any", "print(4)\n").starts_with("{\"stamp\":"));
    assert!(b.post("api/save?name=%C3%A9t%C3%A9%20deux.coli", "print(5)\n").starts_with("{\"stamp\":"));
    assert!(b.get("api/file?name=%C3%A9t%C3%A9+deux.coli").starts_with(b"{\"text\":\"print(5)")); // the space of a browser
    assert!(b.dir.join("in/été deux.coli").exists());

    // blocks and text, mistakes in the language of the page
    assert_eq!(b.post("api/read", "x = 1\n"), "{\"tree\":[{\"kind\":\"set\",\"src\":\"x = 1\",\"args\":[{\"kind\":\"name\",\"text\":\"x\"},{\"kind\":\"number\",\"text\":\"1\"}]}]}");
    assert_eq!(b.post("api/write", "[{\"id\":4,\"kind\":\"break\"}]"), "{\"text\":\"break\\n\",\"lines\":[[4,1]]}");
    assert!(b.post("api/write", "[{").starts_with("{\"error\":"));
    assert_eq!(b.post("api/check?name=first.coli", "print(1)\n"), "{}");
    let wrong = b.post("api/check?name=first.coli&language=fr", "print(1)\nprint(xy)\n");
    assert!(wrong.starts_with("{\"mistake\":{\"line\":2,\"column\":7,\"message\":\"`xy` n'existe pas"), "{wrong}");

    // step by step, with the files of the folder
    let steps = b.post("api/steps?name=first.coli&language=fr", "0.5 1000 0 50 2026-12-27\0t = read_file(\"first.coli\")\nn = ask(\"é? \")\nprint([1][5])\n\0Zoé");
    assert!(steps.starts_with("{\"steps\":[{\"line\":1,") && steps.contains("{\"name\":\"t\",\"kind\":\"text\",\"value\":\"\\\"print(4)") && steps.contains("\"end\":\"fail\",\"line\":3,\"file\":0,\"message\":\"il n'y a pas"), "{steps}");
    assert!(b.post("api/steps?name=../a.coli", "").starts_with("{\"error\":"));

    // the text of the page runs, not the one of the file; what is shown comes at once
    let run = |name: &str, program: &str| BufReader::new(b.send(&format!("POST {}api/run?name={name}", b.base), &format!("Host: {}\r\n", b.host), program));
    let next = |r: &mut BufReader<TcpStream>| loop {
        let mut l = String::new();
        assert!(r.read_line(&mut l).unwrap() > 0, "it stopped too early");
        if l.starts_with('{') {
            return l.trim().to_string();
        }
    };
    let mut r = run("new.coli", "n = ask(\"é? \")\nprint(\"hi {n}\")\nprint([1][5])\n");
    assert_eq!(next(&mut r), "{\"out\":\"é? \"}");
    assert_eq!(b.post("api/type", "Zoé\n"), "{}");
    assert_eq!(next(&mut r), "{\"out\":\"hi Zoé\\n\"}");
    assert!(next(&mut r).starts_with("{\"bad\":\"Error on line 3: "));
    assert_eq!(next(&mut r), "{\"end\":1}");
    assert!(!b.dir.join("in/new.coli").exists());

    let mut r = run("new.coli", "print(\"go\")\nrepeat\n    x = 1\n");
    assert_eq!(next(&mut r), "{\"out\":\"go\\n\"}");
    b.post("api/stop", "");
    let end = next(&mut r);
    assert!(end.starts_with("{\"end\":") && end != "{\"end\":0}", "{end}");

    let mut r = run("new.coli", &text("blocks/start/en/flower.coli"));
    assert_eq!(next(&mut r), "{\"end\":0}");
}

/// The page reads slowly, so the end of what the program shows is still on its way when it fails.
#[test]
fn a_mistake_comes_after_what_was_shown() {
    let _limit = limit::start();
    let b = Blocks::start("order");
    let run = |program: &str, wait: u64| {
        let c = b.send(&format!("POST {}api/run?name=a.coli", b.base), &format!("Host: {}\r\n", b.host), program);
        std::thread::sleep(std::time::Duration::from_millis(wait));
        let lines = BufReader::new(c).lines().map(|l| l.unwrap()).filter(|l| l.starts_with('{'));
        // all that is of the same kind together: (out, "..."), (bad, "..."), (end, "1")
        let mut all: Vec<(String, String)> = vec![];
        for l in lines {
            let (kind, text) = l[2..l.len() - 1].split_once("\":").unwrap();
            let text = text.trim_matches('"');
            match all.last_mut().filter(|a| a.0 == kind) {
                Some(a) => a.1 += text,
                None => all.push((kind.into(), text.into())),
            }
        }
        all
    };
    let bad = |all: &[(String, String)]| all.iter().map(|a| a.0.as_str()).collect::<Vec<_>>() == ["out", "bad", "end"] && all[1].1.starts_with("Error on line 3: ") && all[2].1 == "1";
    // more than all the pipes and the network can hold, with letters of two bytes
    let all = run("for i in 1 to 9000\n    print(\"é\" * 499 + \"!\")\nfail(\"no\")\n", 1000);
    let kinds: Vec<_> = all.iter().map(|a| (&a.0, a.1.len())).collect();
    assert!(bad(&all) && all[0].1 == ("é".repeat(499) + "!\\n").repeat(9000), "{kinds:?}");
    let all = run("x = [1]\nx.clear()\nx.pop()\n", 0);
    assert!(all[0].0 == "bad" && all[0].1.starts_with("Error on line 3: ") && all[1].0 == "end", "{all:?}");
    // what is read at once, 8192 bytes, ends in a letter or in what tells where the mistake goes
    for _ in 0..30 {
        let all = run("print(\"one\")\nwrite(\"x\" * random(8150, 8190) + \"é\")\nfail(\"no\")\n", 0);
        assert!(bad(&all) && all[0].1.trim_start_matches("one\\n").trim_start_matches('x') == "é", "{all:?}");
    }
}

#[test]
fn it_stops_with_its_page() {
    let _limit = limit::start();
    let mut b = Blocks::start("stop");
    let page = b.send(&format!("GET {}api/alive", b.base), &format!("Host: {}\r\n", b.host), "");
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(b.child.try_wait().unwrap().is_none());
    drop(page);
    for _ in 0..60 {
        if b.child.try_wait().unwrap().is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    panic!("it is still there");
}

#[test]
fn the_page_is_whole() {
    let _limit = limit::start();
    let b = Blocks::start("page");
    let all = files("blocks");
    let mut size = 0;
    for f in &all {
        let real = std::fs::read(root().join(f)).unwrap();
        size += if f.contains("/start/") || f == "blocks/words/en.js" { 0 } else { real.len() };
        let given = b.get(f);
        if f == "blocks/index.html" {
            assert!(String::from_utf8(given).unwrap().contains("data-place=\"computer\""));
        } else {
            assert!(given == real, "{f} is not in PAGE (src/blocks.rs)");
        }
    }
    assert!(all.len() > 30 && size < 250_000, "{} files, {size} bytes", all.len());
    assert!(b.get("icon.svg").starts_with(b"<svg"));
}

/// The names (true) and the texts (false) of an object in JavaScript, in order.
fn pieces(js: &str) -> Vec<(bool, String)> {
    let c: Vec<char> = js.chars().collect();
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        let mut t = String::new();
        if c[i] == '/' && c.get(i + 1) == Some(&'/') {
            i += c[i..].iter().position(|x| *x == '\n').unwrap_or(c.len() - i);
            continue;
        } else if c[i] == '"' {
            i += 1;
            while c[i] != '"' {
                i += usize::from(c[i] == '\\');
                t.push(c[i]);
                i += 1;
            }
            i += 1;
        } else if c[i].is_alphanumeric() {
            while c[i].is_alphanumeric() {
                t.push(c[i]);
                i += 1;
            }
            if c[i] != ':' {
                continue;
            }
        } else {
            i += 1;
            continue;
        }
        out.push((c.get(i) == Some(&':'), t));
    }
    out
}

#[test]
fn each_language_has_all_the_words() {
    let _limit = limit::start();
    let whole = |name: &str| {
        let t = text(name);
        // the examples of the blocks stay in English in en.js
        let (a, rest) = t.split_once("samples: {").unwrap();
        pieces(&(a.to_string() + rest.split_once('}').unwrap().1))
    };
    let en = whole("blocks/words/en.js");
    let holes = |t: &str| {
        let mut v: Vec<String> = t.match_indices(['%', '{']).map(|(i, _)| t[i..].chars().take(2).collect()).collect();
        v.sort();
        v
    };
    // what a translation may leave as it is
    let same = [
        "Blockibri", "Colibri", "OK", "Menu", "Pause", "Messages", "Variables", "Maths", "Quiz", "Ctrl D", "Ctrl C, X, V", "Ctrl Z", "M", "Alt ↑ ↓", "Alt ← →", "tab", // the page, the keys
        "orange", "volume", "Internet", "code", "port", // both languages have these words
    ];
    for f in files("blocks/words") {
        let mine = whole(&f);
        for (_, t) in en.iter().zip(&mine).filter(|(a, b)| !a.0 && a.1 == b.1 && f != "blocks/words/en.js").map(|(a, _)| a) {
            let letters: String = t.replace("%f", "").replace("%s", "").chars().filter(|c| c.is_alphabetic()).collect();
            assert!(letters.len() < 2 || same.contains(&t.as_str()), "{f}: \"{t}\" is still in English");
        }
        for (a, b) in en.iter().zip(&mine) {
            assert!(a.0 == b.0 && if a.0 { a.1 == b.1 } else { holes(&a.1) == holes(&b.1) }, "{f}: {a:?} is not like {b:?}");
        }
        assert_eq!(en.len(), mine.len(), "{f}");
    }
    let known: Vec<&str> = en.iter().filter(|p| p.0).map(|p| p.1.as_str()).collect();
    let mut used = 0;
    for f in files("blocks/js").into_iter().chain(["blocks/index.html".into()]) {
        let t = text(&f);
        let calls = t.match_indices(" t(\"").chain(t.match_indices("(t(\"")).chain(t.match_indices("[t(\"")).map(|(i, m)| &t[i + m.len()..]);
        let marks = t.split("data-t=\"").skip(1).flat_map(|p| p.split('"').next().unwrap().split(' ')).map(|p| p.split(':').nth(1).unwrap());
        for key in calls.map(|p| p.split('"').next().unwrap()).chain(marks) {
            assert!(known.contains(&key), "{f}: no word for {key}");
            used += 1;
        }
    }
    assert!(used > 100, "{used}");
}

/// The blocks of all the functions that a program can use have words, not only their English name.
#[test]
fn each_function_has_its_words() {
    let _limit = limit::start();
    let words = text("blocks/words/en.js");
    let inside = text("src/included.rs"); // what a program can't use is named there
    let mut missing = vec![];
    let mut need = |key: String| if !words.contains(&format!("    \"{key}\": ")) { missing.push(key) };
    let all = text("editors/vscode/words.json");
    let part = |name: &str| all.split_once(&format!("\"{name}\": [")).unwrap().1.split_once("\n  ]").unwrap().0.to_string();
    let uses = |t: &str| t.split("\"use\": \"").skip(1).map(|p| p.split(['(', '"']).next().unwrap().to_string()).collect::<Vec<_>>();
    uses(&part("functions")).iter().filter(|n| *n != "pi").for_each(|n| need(if n == "pick" { "pick_item".into() } else { n.clone() }));
    for kind in ["list", "text", "map"] {
        uses(&part(kind)).iter().for_each(|n| need(format!(".{}", n.rsplit('.').next().unwrap())));
    }
    for f in files("included").into_iter().chain(files("packages")).filter(|f| f.ends_with(".coli")) {
        let module = Path::new(&f).file_stem().unwrap().to_string_lossy().into_owned();
        let t = text(&f);
        // in a package, what serves only inside is not in the comment at its top or in its README
        let shown = |n: &str| f.starts_with("included") && !inside.contains(&format!("\"{n}\"")) || text("packages/README.md").contains(&format!("{module}.{n}("));
        t.lines().filter_map(|l| l.strip_prefix("func ")).map(|l| l.split('(').next().unwrap()).filter(|n| shown(n)).for_each(|n| need(format!("{module}.{n}")));
    }
    assert!(missing.is_empty(), "blocks/words/en.js has nothing for {missing:?}");
}

/// The examples of the blocks are in the language of the page too.
#[test]
fn the_examples_are_translated() {
    let _limit = limit::start();
    let t = text("blocks/js/catalog.js");
    let (_, t) = t.split_once("FAMILIES = [").unwrap();
    let t = t.split_once("export const FIRST_FAMILIES").unwrap().0.replace("\\\"", "\u{1}");
    // values of Colibri, letters, names of people
    let same = ["Zoe", "Max", "Li", "kiwi", "black", "white", "red", "orange", "green", "right", "space", "dark"];
    for f in files("blocks/words").into_iter().filter(|f| f != "blocks/words/en.js") {
        let words = text(&f);
        let samples = words.split_once("samples: {").unwrap().1.split_once("\n  },").unwrap().0;
        for s in t.split('\u{1}').skip(1).step_by(2).filter(|s| !same.contains(s) && s.chars().filter(|c| c.is_alphabetic()).count() > 1) {
            let s = s.split('{').next().unwrap();
            assert!(samples.contains(&format!("\"{s}\": ")) || samples.contains(&format!("\"\\\"{s}\\\"\": ")) || samples.contains(&format!("\"{}\": ", s.trim())), "{f}: samples has nothing for \"{s}\"");
        }
    }
}

/// The page starts in English, or in the language of COLIBRI_LANG: never in the one of the computer.
#[test]
fn the_page_speaks_like_coli() {
    let _limit = limit::start();
    for f in ["blocks/js/main.js", "playground/site/language.js", "playground/site/index.html", "runtime/page.js"] {
        assert!(!text(f).contains("navigator.language"), "{f}");
    }
    for (language, want) in [("fr_FR.UTF-8", "fr"), ("en", "en"), ("", "en"), ("xxx", "en")] {
        let b = Blocks::start_in(&format!("speaks-{want}-{}", language.len()), language);
        let page = String::from_utf8(b.get("blocks/")).unwrap();
        assert!(page.contains(&format!("data-place=\"computer\" data-language=\"{want}\"")), "{language}");
    }
    assert!(!text("blocks/index.html").contains("data-language"));
}

#[test]
fn the_ready_projects_work() {
    let _limit = limit::start();
    let all = files("blocks/start");
    assert_eq!(all.len() % 8, 0);
    for f in &all {
        let coli = |args: &[&str]| {
            let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
            c.args(args).current_dir(root()).env("COLIBRI_LANG", "en").env("COLIBRI_NO_WINDOW", "20").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut p = c.spawn().unwrap();
            let _ = p.stdin.take().unwrap().write_all((1..=20).map(|i| format!("{i}\n")).collect::<String>().as_bytes());
            let o = p.wait_with_output().unwrap();
            (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
        };
        let (code, says) = coli(&["run", f]);
        assert_eq!(code, 0, "{f}: {says}");
        assert_eq!(coli(&["tidy", "--check", f]).0, 0, "{f}");
        let (id, page) = (Path::new(f).file_stem().unwrap().to_string_lossy(), text("blocks/js/projects.js"));
        assert!(page.contains(&format!("\"{id}\"")) && page.contains(&format!("\n  {id}: {{ en: ")), "{f} has no picture: see assets/ideas.py");
    }
}

/// The page to try Colibri and Blockibri show the same windows: each message of the worker is for both.
#[test]
fn windows_on_the_web() {
    let _limit = limit::start();
    let worker = text("playground/site/worker.js");
    let sent = worker.split("postMessage({ ").skip(1).map(|t| t.split([':', ' ', ',']).next().unwrap());
    let window: Vec<&str> = sent.filter(|n| !["out", "state"].contains(n)).collect();
    assert!(window.len() >= 7, "{window:?}");
    for page in ["playground/site/index.html", "blocks/js/stage.js"] {
        let t = text(page);
        for n in &window {
            assert!(t.contains(&format!("if (m.{n}")), "{page} forgets the message {n}");
        }
    }
}
