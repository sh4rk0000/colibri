//! `coli step`: keys in, screens out; and the messages of an editor that debugs.

mod limit;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// Tests run at the same time: two of them with the same name must not share a folder.
fn number() -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    format!("{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}
fn folder(name: &str, program: &str) -> Folder {
    let dir = std::env::temp_dir().join(format!("colibri-step-{name}-{}", number()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.coli"), program).unwrap();
    Folder(dir.canonicalize().unwrap())
}
fn coli(dir: &Path, args: &[&str], language: &str) -> Child {
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.args(args).current_dir(dir).env("COLIBRI_LANG", language);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
}
fn step(name: &str, program: &str, keys: &str, language: &str) -> String {
    let dir = folder(name, program);
    let mut p = coli(&dir.0, &["step", "a.coli"], language);
    let _ = p.stdin.take().unwrap().write_all(keys.as_bytes());
    let o = p.wait_with_output().unwrap();
    (String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap()).replace("\r\n", "\n")
}
/// The line of each screen, like "2 6 7".
fn places(screens: &str) -> String {
    screens.lines().filter(|l| l.starts_with('>')).map(|l| l[1..].split_whitespace().next().unwrap()).collect::<Vec<_>>().join(" ")
}

const PROGRAM: &str = "func twice(n)
    r = n * 2
    return r

total = 0
for i in 1 to 3
    total += twice(i)
print(\"total\", total)
name = ask(\"Who? \")
names = [name, \"Bob\"]
print(names[5])
";

#[test]
fn keys() {
    let _limit = limit::start();
    let go = |keys: &str| places(&step("keys", PROGRAM, keys, "en"));
    assert_eq!(go("\n\n\n\nq"), "5 6 7 6 7");
    assert_eq!(go("\n\niiiq"), "5 6 7 2 3 6"); // after a function, back on the loop
    assert_eq!(go("\n\niobq"), "5 6 7 2 6 7");
    assert_eq!(go("9\nbbq"), "5 9 8 6");
    assert_eq!(go("2\n2\nbq"), "5 2 2 7");
    assert_eq!(go("\x1b[C\x1b[Dq"), "5 6 5"); // the arrows
    assert_eq!(go(""), "5");
    // to the end, where the mistake is shown with its line; then back, with the same answer
    let all = step("end", PROGRAM, "gZoe\nbb\nq", "en");
    assert_eq!(places(&all), "5 11 10 9 10", "{all}");
    for want in ["\nError on line 11: there is no item number 5: this list has 2 (numbers go from 0 to 1)\n", "names = [\"Zoe\", \"Bob\"]", "* name = \"Zoe\"", "  total 12\n  Who? Zoe\n", "in twice"] {
        assert_eq!(all.contains(want), want != "in twice", "{want}\n{all}");
    }
    let inside = step("inside", PROGRAM, "3\nq", "fr");
    assert!(inside.contains("dans twice, appelée à la ligne 7") && inside.contains("le programme principal") && inside.contains(" r = 2"), "{inside}");
}
#[test]
fn the_same_things_happen_again() {
    let _limit = limit::start();
    let program = "a = random(1, 1000000)\nt = time()\nwrite_file(\"made.txt\", \"{a}\")\nb = read_file(\"made.txt\")\nwait(1000)\nlate = time() - t >= 1000\nprint(a, b, late)\nx = 0\nx = 1\n";
    let all = step("again", program, "gbbbbbbbbgq", "en");
    let shown: Vec<_> = all.lines().filter(|l| l.ends_with(" true") && !l.contains("late")).collect();
    assert!(shown.len() > 2 && shown.iter().all(|l| *l == shown[0]), "{all}");
    let numbers: Vec<_> = shown[0].split_whitespace().collect();
    assert_eq!(numbers[0], numbers[1]);
    // nothing is really written
    let dir = folder("files", "write_file(\"new.txt\", \"x\")\nappend_file(\"old.txt\", \" and more\")\nprint(read_file(\"old.txt\"), list_files(\".\"))\ndelete_file(\"old.txt\")\nprint(file_exists(\"old.txt\"))\n");
    std::fs::write(dir.0.join("old.txt"), "old").unwrap();
    let mut p = coli(&dir.0, &["step", "a.coli"], "en");
    p.stdin.take().unwrap().write_all(b"gq").unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    assert!(out.contains("old and more [\"a.coli\", \"new.txt\", \"old.txt\"]") && out.contains("  false"), "{out}");
    assert!(!dir.0.join("new.txt").exists() && std::fs::read_to_string(dir.0.join("old.txt")).unwrap() == "old");
}
#[test]
fn functions_as_values_and_match() {
    let _limit = limit::start();
    let program = "func age(p)
    return p[1]
func twice(n)
    return n * 2
list = [[1, 9], [2, 3]]
list.sort_by(age)
f = twice
match f(4)
    7
        print(\"no\")
    8, 9
        print(\"yes\")
    else
        pass
print(list)
";
    let all = step("values", program, "iiiiiiiiiiig", "en");
    assert_eq!(places(&all), "5 6 2 2 7 8 4 12 15", "{all}");
    for want in ["in age, called on line 6", "* p = [2, 3]", "* f = twice", "in twice, called on line 8", "  yes\n  [[2, 3], [1, 9]]\n"] {
        assert!(all.contains(want), "{want}\n{all}");
    }
}
/// All the moves of an editor, that looks at everything each time. What the program shows, and its mistake.
fn look_everywhere(file: &Path, args: &str, moves: &[&str]) -> (String, String) {
    let place = file.to_str().unwrap().replace('\\', "\\\\");
    let mut e = Editor::new(file.parent().unwrap());
    let (mut shown, mut problem, mut i) = (String::new(), String::new(), 0);
    e.send("launch", &format!("\"program\":\"{place}\",\"args\":[{args}]"));
    loop {
        let m = e.read();
        if m.contains("\"event\":\"initialized\"") {
            e.send("configurationDone", "");
        } else if m.contains("\"category\":\"stdout\"") {
            shown += &unquote(m.split("\"output\":\"").nth(1).unwrap());
        } else if m.contains("The program asks something") {
            e.send("evaluate", "\"expression\":\"20\",\"context\":\"repl\"");
            e.until("\"output\":\"20\\n\""); // the answer, that a terminal would show
        } else if m.contains("\"event\":\"stopped\"") {
            problem = m.split("\"text\":\"").nth(1).map_or(String::new(), unquote);
            let calls = e.ask("stackTrace", "");
            for frame in calls.split("{\"id\":").skip(1).take(3).map(|f| f.split(',').next().unwrap()) {
                let scopes = e.ask("scopes", &format!("\"frameId\":{frame}"));
                for n in scopes.split("\"variablesReference\":").skip(1).map(|n| n.split(',').next().unwrap()) {
                    e.ask("variables", &format!("\"variablesReference\":{n}"));
                }
            }
            e.send(moves.get(i).unwrap_or(&"continue"), "");
            i += 1;
        } else if m.contains("\"event\":\"terminated\"") {
            return (shown, problem);
        }
    }
}
/// The text up to its last quote.
fn unquote(t: &str) -> String {
    let (mut out, mut letters) = (String::new(), t.chars());
    while let Some(c) = letters.next().filter(|c| *c != '"') {
        out.push(match (c, if c == '\\' { letters.next() } else { None }) {
            (_, Some('n')) => '\n',
            (_, Some('u')) => char::from_u32(u32::from_str_radix(&letters.by_ref().take(4).collect::<String>(), 16).unwrap()).unwrap(),
            (_, Some(c)) | (c, None) => c,
        });
    }
    out
}

/// Looking at a program changes nothing, wherever we go in it: into, out, back, far.
#[test]
fn every_program_shows_the_same() {
    let _limit = limit::start();
    let mut n = 0;
    for f in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ok")).unwrap().map(|f| f.unwrap().path()) {
        let name = f.file_stem().unwrap().to_str().unwrap().to_string();
        // the others have a window, visitors, or a `parallel` that must refuse something: here it is one core
        if f.extension().is_none_or(|e| e != "coli") || (name.starts_with("module_") && name != "module_json") || name.starts_with("parallel") || name == "packages_tiles" {
            continue;
        }
        n += 1;
        let dir = folder("all", "");
        let args = format!("\"{}\",\"é b\"", dir.0.to_str().unwrap().replace('\\', "\\\\"));
        let want = std::fs::read_to_string(f.with_extension("out")).unwrap();
        let mixed: Vec<&str> = (0..60).map(|i| ["stepIn", "next", "stepIn", "stepBack", "stepIn", "stepIn", "stepOut", "next", "stepIn", "stepIn", "stepBack"][(i * 7 + n) % 11]).collect();
        for moves in [&[][..], &mixed] {
            let (shown, problem) = look_everywhere(&f, &args, moves);
            assert!(problem.is_empty() && shown == want, "{name}: {problem}\n{shown}");
        }
        for keys in ["gbbbiiiq", "iiiiiiobbiii\n\n\nob9\nbiio\ngbq"] {
            let mut p = coli(f.parent().unwrap(), &["step", f.file_name().unwrap().to_str().unwrap(), dir.0.to_str().unwrap(), "é b"], "en");
            let _ = p.stdin.take().unwrap().write_all(keys.as_bytes());
            let o = p.wait_with_output().unwrap();
            assert!(o.status.success() && o.stderr.is_empty(), "{name}, {keys:?}: {}", String::from_utf8_lossy(&o.stderr));
        }
    }
    assert!(n > 20, "{n}");
}
#[test]
fn the_end_after_a_function() {
    let _limit = limit::start();
    let program = "func f(n)\n    v = n\n    return v\nprint(f(0), f(5))\n";
    let all = step("last", program, "gbi\nogq", "en");
    assert_eq!(places(&all), "4 4 2 3", "{all}");
    assert!(all.matches("The program is finished.").count() == 2 && !all.contains("mistake"), "{all}");
    // a function too deep, and then the others are still in their place
    let deep = "func down(n)\n    if n == 0\n        return 0\n    return down(n - 1) + 1\nfunc endless(n)\n    if n < 0\n        return 0\n    return endless(n + 1) + 1\nfunc safe()\n    x = 1\n    try\n        x = endless(1)\n    catch e\n        print(e)\n    return x\nprint(down(50000))\nprint(safe())\n";
    let all = step("deep", deep, "15\n\ngq", "en");
    assert!(all.contains("in safe, called on line 17\n") && all.contains("  50000\n  a function calls itself too many times without stopping\n  1\n"), "{all}");
    assert_eq!(places(&all), "16 15", "{all}");
}
#[test]
fn what_cant_be_done_is_said() {
    let _limit = limit::start();
    let t = step("serve", "import web\nsite = web.serve(0)\nsite.next()\n", "q", "en");
    assert!(t.starts_with("Error: `web.serve` doesn't work step by step\nHint: "), "{t}");
    let t = step("window", "import game\ngame.open(\"x\", 300, 200)\nwhile game.running()\n    w = game.width()\n", "\n\n\n\nq", "en");
    assert!(t.contains("the window is not shown") && t.contains("w = 300"), "{t}");
    let t = step("module", "import ui\nui.open(\"x\")\nn = 5\nwhile ui.running()\n    n += 1\n", "\n\n\n\nq", "en");
    assert!(t.contains("* n = 6") && !t.contains("ui.letters ="), "{t}");
    let t = step("wrong", "x = nme\n", "q", "en");
    assert!(t.starts_with("Error in a.coli, line 1: `nme` doesn't exist"), "{t}");
}

struct Editor {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    seq: usize,
}
impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Editor {
    fn new(dir: &Path) -> Editor {
        let mut child = coli(dir, &["step", "--debugger"], "en");
        Editor { to: child.stdin.take().unwrap(), from: BufReader::new(child.stdout.take().unwrap()), child, seq: 0 }
    }
    fn send(&mut self, command: &str, arguments: &str) {
        self.seq += 1;
        let m = format!("{{\"seq\":{},\"type\":\"request\",\"command\":\"{command}\",\"arguments\":{{{arguments}}}}}", self.seq);
        write!(self.to, "Content-Length: {}\r\n\r\n{m}", m.len()).unwrap();
        self.to.flush().unwrap();
    }
    fn read(&mut self) -> String {
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        let n = line.trim().strip_prefix("Content-Length: ").unwrap_or_else(|| panic!("{line}")).parse().unwrap();
        self.from.read_line(&mut line).unwrap();
        let mut b = vec![0; n];
        self.from.read_exact(&mut b).unwrap();
        String::from_utf8(b).unwrap()
    }
    /// The next message that has this, without those before.
    fn until(&mut self, what: &str) -> String {
        for _ in 0..200 {
            let m = self.read();
            if m.contains(what) {
                return m;
            }
        }
        panic!("no {what}");
    }
    fn ask(&mut self, command: &str, arguments: &str) -> String {
        self.send(command, arguments);
        let seq = format!("\"request_seq\":{},", self.seq);
        self.until(&seq)
    }
    /// Goes on, then where it stops: "breakpoint 3".
    fn go(&mut self, command: &str) -> String {
        self.send(command, "\"threadId\":1");
        self.place()
    }
    fn place(&mut self) -> String {
        let m = self.until("\"event\":\"stopped\"");
        let why = m.split("\"reason\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        let m = self.ask("stackTrace", "\"threadId\":1");
        format!("{why} {}", m.split("\"line\":").nth(1).unwrap().split(',').next().unwrap())
    }
}

#[test]
fn an_editor() {
    let _limit = limit::start();
    let dir = folder("editor", PROGRAM);
    let file = dir.0.join("a.coli").to_str().unwrap().replace('\\', "\\\\");
    let mut e = Editor::new(&dir.0);
    assert!(e.ask("initialize", "\"adapterID\":\"colibri\",\"linesStartAt1\":true").contains("\"supportsStepBack\":true"));
    e.send("launch", &format!("\"program\":\"{file}\",\"stopOnEntry\":false"));
    e.until("\"event\":\"initialized\"");
    // line 4 is empty: the next one is where the program can stop
    let m = e.ask("setBreakpoints", &format!("\"source\":{{\"path\":\"{file}\"}},\"breakpoints\":[{{\"line\":3}},{{\"line\":4}},{{\"line\":99}}]"));
    assert!(m.contains("[{\"verified\":true,\"line\":3},{\"verified\":true,\"line\":5},{\"verified\":false,\"line\":99}]"), "{m}");
    e.send("configurationDone", "");
    assert_eq!(e.place(), "breakpoint 5");
    assert_eq!(e.go("continue"), "breakpoint 3");
    let m = e.ask("stackTrace", "");
    assert!(m.contains("\"name\":\"twice\",\"line\":3,") && m.contains("\"name\":\"the main program\",\"line\":7,") && m.contains("\"totalFrames\":2"), "{m}");
    let m = e.ask("scopes", "\"frameId\":2");
    assert!(m.contains("[{\"name\":\"Variables\",\"variablesReference\":1,\"expensive\":false},{\"name\":\"The main program\",\"variablesReference\":2,"), "{m}");
    assert!(e.ask("variables", "\"variablesReference\":1").contains("[{\"name\":\"n\",\"value\":\"1\",\"variablesReference\":0},{\"name\":\"r\",\"value\":\"2\",\"variablesReference\":0}]"));
    assert!(e.ask("evaluate", "\"expression\":\"total\",\"frameId\":2,\"context\":\"hover\"").contains("\"result\":\"0\""));
    assert!(e.ask("evaluate", "\"expression\":\"nothing\",\"frameId\":2").contains("\"success\":false"));
    assert_eq!(e.go("stepOut"), "step 6");
    assert_eq!(e.go("next"), "step 7");
    assert_eq!(e.go("stepIn"), "step 2");
    assert_eq!(e.go("stepBack"), "step 7");
    assert_eq!(e.go("next"), "breakpoint 3"); // also inside what is jumped over
    assert_eq!(e.go("reverseContinue"), "breakpoint 3");
    e.ask("setBreakpoints", &format!("\"source\":{{\"path\":\"{file}\"}},\"breakpoints\":[]"));
    e.send("continue", "");
    assert!(e.until("\"category\":\"stdout\"").contains("\"output\":\"total 12\\n\""));
    e.until("The program asks something");
    e.ask("evaluate", "\"expression\":\"Zoé\",\"context\":\"repl\"");
    let m = e.until("\"event\":\"stopped\"");
    assert!(m.contains("\"reason\":\"exception\",\"text\":\"Error on line 11: there is no item number 5"), "{m}");
    e.ask("scopes", "\"frameId\":1");
    let m = e.ask("variables", "\"variablesReference\":1");
    let list = m.split("\"name\":\"names\",\"value\":\"[\\\"Zoé\\\", \\\"Bob\\\"]\",\"variablesReference\":").nth(1).unwrap_or_else(|| panic!("{m}")).split('}').next().unwrap().to_string();
    assert!(e.ask("variables", &format!("\"variablesReference\":{list}")).contains("{\"name\":\"1\",\"value\":\"\\\"Bob\\\"\""));
    e.send("continue", "");
    e.until("\"event\":\"terminated\"");
}
#[test]
fn an_editor_can_pause_and_leave() {
    let _limit = limit::start();
    let dir = folder("pause", "n = 0\nwhile true\n    n += 1\n");
    let file = dir.0.join("a.coli").to_str().unwrap().replace('\\', "\\\\");
    let mut e = Editor::new(&dir.0);
    e.ask("initialize", "");
    e.send("launch", &format!("\"program\":\"{file}\""));
    e.until("\"event\":\"initialized\"");
    e.send("configurationDone", "");
    assert_eq!(e.place(), "entry 1");
    e.ask("continue", "");
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(e.go("pause").starts_with("pause "));
    e.ask("continue", "");
    e.ask("disconnect", "");
    assert!(e.child.wait().unwrap().success());

    std::fs::write(dir.0.join("a.coli"), "x = nme\n").unwrap();
    let mut e = Editor::new(&dir.0);
    let m = e.ask("launch", &format!("\"program\":\"{file}\""));
    assert!(m.contains("\"success\":false") && m.contains("line 1: `nme` doesn't exist"), "{m}");
    e.until("\"event\":\"terminated\"");
}
