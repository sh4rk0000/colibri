//! `coli tidy`: ugly programs and their tidy form (tidy.txt), then every program of this repository.

mod limit;

use std::path::{Path, PathBuf};
use std::process::Command;

fn coli(dir: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_coli")).args(args).current_dir(dir).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn temp(name: &str) -> Temp {
    let dir = std::env::temp_dir().join(format!("colibri-tidy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Temp(dir)
}
fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn ugly_programs_become_tidy() {
    let _limit = limit::start();
    let t = temp("ugly");
    let f = t.0.join("a.coli");
    let all = std::fs::read_to_string(root().join("tests/tidy.txt")).unwrap();
    // spaces at the end of a line can be seen there: they have a | after them
    let real = |s: &str| s.replace('→', "\t").replace(" |\n", " \n");
    let mut bad = String::new();
    for case in all.split("===\n") {
        let (ugly, want) = case.split_once("---\n").unwrap();
        let (ugly, want) = (real(ugly), real(want));
        for crlf in [false, true] {
            let lines = |s: &str| if crlf { s.replace('\n', "\r\n") } else { s.to_string() };
            std::fs::write(&f, lines(&ugly)).unwrap();
            let (code, says) = coli(&t.0, &["tidy", "a.coli"]);
            let got = std::fs::read_to_string(&f).unwrap();
            let fine = if want == "Error\n" {
                code == 1 && says.starts_with("Error in a.coli, line ") && got == lines(&ugly)
            } else {
                let again = coli(&t.0, &["tidy", "--check", "a.coli"]);
                code == 0 && got == lines(&want) && again == (0, "Everything is already tidy.\n".into())
            };
            if !fine {
                bad += &format!("--- program\n{ugly}--- got (exit {code}) {says}\n{got}");
            }
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap().flatten() {
        if f.path().is_dir() {
            copy(&f.path(), &to.join(f.file_name()));
        } else if f.path().extension().is_some_and(|e| e == "coli") {
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }
}
fn all(dir: &Path, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        if f.path().is_dir() {
            all(&f.path(), out);
        } else {
            out.push(f.path());
        }
    }
}

#[test]
fn our_programs_are_tidy() {
    let _limit = limit::start();
    let (code, says) = coli(root(), &["tidy", "--check", "examples", "included", "packages", "bench"]);
    assert_eq!(code, 0, "{says}");
}

/// `tidy` keeps the spaces around a sign that it doesn't know: a new one must be in both lists.
#[test]
fn tidy_knows_every_sign() {
    let _limit = limit::start();
    let signs = |file: &str, list: &str| {
        let src = std::fs::read_to_string(root().join(file)).unwrap();
        let part = src.split_once(list).unwrap().1.split_once("];").unwrap().0;
        part.split('"').skip(1).step_by(2).map(|s| s.to_string()).collect::<Vec<_>>()
    };
    let known = signs("src/tidy.rs", "const KNOWN: &[&str] = &[");
    let missing: Vec<_> = signs("src/syntax.rs", "const SYMBOLS: &[&str] = &[").into_iter().filter(|s| s != "." && !known.contains(s)).collect();
    assert!(known.len() > 20 && missing.is_empty(), "missing in KNOWN: {missing:?}");
}

/// Other spaces, but the same lines and the same program.
fn spoil(text: &str, how: usize) -> String {
    let (mut out, mut long) = (String::new(), false);
    for l in text.lines() {
        let inside = long;
        long ^= l.matches("\"\"\"").count() % 2 == 1;
        let body = l.trim_start_matches(' ');
        let spaces = l.len() - body.len();
        if inside || spaces % 4 != 0 {
            out += l;
        } else {
            out += &["\t", "  ", "       "][how].repeat(spaces / 4);
            if body.contains(['"', '\'', '#']) {
                out += body;
            } else {
                let less = |s: &str| [" = ", " + ", " * ", ", ", " < ", " / "].iter().fold(s.to_string(), |s, sign| s.replace(sign, sign.trim()));
                out += &if how == 0 { less(body) } else { body.replace(", ", "  ,  ").replace('(', "( ").replace('[', "[  ").replace(" + ", " +  ") };
            }
        }
        out += if inside || long { "\n" } else { ["  \n", "\t\n", "\n"][how] };
    }
    out
}

#[test]
fn tidy_keeps_the_meaning() {
    let _limit = limit::start();
    let t = temp("same");
    for d in ["examples", "included", "packages", "bench", "tests/ok"] {
        copy(&root().join(d), &t.0.join(d));
    }
    let mut files = vec![];
    all(&t.0, &mut files);
    assert!(files.len() > 40);
    // the empty lines that tidy adds change the numbers of the lines: compared without them
    let thin = |s: &str| s.lines().filter(|l| !l.trim().is_empty()).map(|l| format!("{l}\n")).collect::<String>();
    let to_c = |text: &[(PathBuf, String)]| {
        text.iter().for_each(|(f, s)| std::fs::write(f, thin(s)).unwrap());
        files.iter().map(|f| coli(&t.0, &["c", f.strip_prefix(&t.0).unwrap().to_str().unwrap()])).collect::<Vec<_>>()
    };
    let read = || files.iter().map(|f| (f.clone(), std::fs::read_to_string(f).unwrap())).collect::<Vec<_>>();
    let old = read();
    let want = to_c(&old);
    assert!(want.iter().filter(|w| w.0 == 0).count() > 40);
    for how in 0..4 {
        for (f, s) in &old {
            std::fs::write(f, if how < 3 { spoil(s, how) } else { s.clone() }).unwrap();
        }
        let (code, says) = coli(&t.0, &["tidy", ".", "tests/ok/packages"]);
        assert_eq!(code, 0, "{says}");
        let got = to_c(&read());
        for ((f, w), g) in files.iter().zip(&want).zip(&got) {
            assert!(w == g, "{how}: {} is not the same after tidy", f.display());
        }
    }
}

#[test]
fn files_and_folders() {
    let _limit = limit::start();
    let t = temp("files");
    let put = |f: &str, s: &str| {
        std::fs::create_dir_all(t.0.join(f).parent().unwrap()).unwrap();
        std::fs::write(t.0.join(f), s).unwrap();
    };
    let get = |f: &str| std::fs::read_to_string(t.0.join(f)).unwrap();
    put("a.coli", "x=1\n");
    put("b.coli", "import missing\nmissing.go( )\n");
    put("good.coli", "x = 1\n");
    put("wrong.coli", "x = = 1\n");
    put("in/c.coli", "\u{feff}x=1");
    put("in/d.txt", "x=1");
    put("packages/p/p.coli", "x=1\n");
    let (code, says) = coli(&t.0, &["tidy", "--check", "a.coli", "good.coli"]);
    assert_eq!((code, says.as_str(), get("a.coli").as_str()), (1, "not tidy: a.coli\n", "x=1\n"));
    put("packages.txt", "");
    let (code, says) = coli(&t.0, &["tidy", "."]);
    let says = says.replace('\\', "/");
    assert!(code == 1 && says.starts_with("tidied a.coli\ntidied b.coli\ntidied in/c.coli\n"), "{says}");
    assert!(says.contains("Error in wrong.coli, line 1: "), "{says}");
    assert_eq!([get("a.coli"), get("b.coli"), get("wrong.coli")], ["x = 1\n", "import missing\nmissing.go()\n", "x = = 1\n"]);
    assert_eq!([get("in/c.coli"), get("in/d.txt"), get("packages/p/p.coli")], ["\u{feff}x = 1\n", "x=1", "x=1\n"]);
    std::fs::write(t.0.join("bytes.coli"), b"x=\"\xff\"").unwrap();
    assert!(coli(&t.0, &["tidy", "bytes.coli"]).1.contains("is not a text file"));

    put("locked.coli", "x=1\n");
    let mut rights = t.0.join("locked.coli").metadata().unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(t.0.join("locked.coli"), rights.clone()).unwrap();
    let (code, says) = coli(&t.0, &["tidy", "locked.coli"]);
    assert!(code == 1 && says.contains("read-only") && get("locked.coli") == "x=1\n", "{says}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        put("real.coli", "x=1\n");
        std::fs::set_permissions(t.0.join("real.coli"), std::fs::Permissions::from_mode(0o741)).unwrap();
        symlink("real.coli", t.0.join("link.coli")).unwrap();
        assert_eq!(coli(&t.0, &["tidy", "link.coli"]).0, 0);
        assert!(t.0.join("link.coli").is_symlink() && get("real.coli") == "x = 1\n");
        assert_eq!(t.0.join("real.coli").metadata().unwrap().permissions().mode() & 0o777, 0o741);
    }
    #[cfg(windows)]
    {
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false); // or it can't be deleted
        std::fs::set_permissions(t.0.join("locked.coli"), rights).unwrap();
    }
    let left: Vec<_> = std::fs::read_dir(&t.0).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with('.')).collect();
    assert!(left.is_empty(), "{left:?}");
}
