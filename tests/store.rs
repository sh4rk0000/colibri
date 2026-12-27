//! `import store`: programs that are killed while they write, and two programs with one file.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("colibri-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn program(dir: &Path, text: &str) -> Command {
    let f = dir.join("program.coli");
    std::fs::write(&f, text).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.arg("run").arg(f).arg(dir.join("data.db")).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}
fn first_line(p: &mut Child) -> (String, BufReader<ChildStdout>) {
    let mut r = BufReader::new(p.stdout.take().unwrap());
    let mut l = String::new();
    r.read_line(&mut l).unwrap();
    (l.trim().to_string(), r)
}

/// Says "n" once n is saved. The big text makes the file be written again and again.
const WRITER: &str = r#"
import store
db = store.open(args()[0])
n = db.get("n", 0)
items = db.get("list", [])
if n > 0 and (n - len(items) < 0 or n - len(items) > 1 or len(db.get("big", "")) % 30000 != 0)
    fail("broken: {n} {len(items)}")
for i, x in items
    if x != i + 1
        fail("broken list")
if n > len(items)                        # stopped between the two
    db.add("list", n)
print(n)
wait(0)
repeat
    n += 1
    db.set("n", n)
    db.add("list", n)
    db.set("big", "x" * 30000)
    print(n)
    wait(0)
"#;

#[test]
fn killed_while_writing() {
    let dir = folder("kill");
    let mut said = 0;
    for turn in 0..60u64 {
        let mut p = program(&dir, WRITER).spawn().unwrap();
        let (first, mut out) = first_line(&mut p);
        let Ok(n) = first.parse::<u64>() else {
            let e = p.wait_with_output().unwrap();
            panic!("turn {turn}: {first} {}", String::from_utf8_lossy(&e.stderr))
        };
        assert!(n >= said, "turn {turn}: {said} was saved, only {n} is there");
        let killer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_micros(turn * 1777 % 60_000));
            p.kill().unwrap();
            p.wait().unwrap();
        });
        let mut l = String::new();
        while out.read_line(&mut l).unwrap() > 0 && l.ends_with('\n') {
            said = l.trim().parse().unwrap();
            l.clear();
            if cfg!(windows) && killer.is_finished() {
                break; // `coli run` was killed; the program stops when nobody reads it
            }
        }
        killer.join().unwrap();
    }
    assert!(said > 60, "{said}");
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n.contains("damaged")).collect();
    assert!(names.is_empty(), "{names:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn two_programs() {
    let dir = folder("two");
    let mut p = program(&dir, "import store\ndb = store.open(args()[0])\ndb.set(\"a\", 1)\nprint(\"ready\")\nwait(0)\nask()\n").stdin(Stdio::piped()).spawn().unwrap();
    let (first, _out) = first_line(&mut p);
    assert_eq!(first, "ready");
    let other = || {
        let o = program(&dir, "import store\ndb = store.open(args()[0])\nprint(db.get(\"a\", 0))\n").output().unwrap();
        String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap()
    };
    let said = other();
    assert!(said.contains("another program is using \"") && said.contains("line 2"), "{said}");
    drop(p.stdin.take()); // `ask` fails: the program ends with an error
    p.wait().unwrap();
    assert_eq!(other(), "1\n");
    std::fs::remove_dir_all(dir).unwrap();
}
