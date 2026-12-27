//! `cargo test`: runs every program of tests/ok (normally, then in "torture" mode where
//! memory is cleaned all the time), and every wrong program of tests/errors.txt.
//! To accept new results: BLESS=1 cargo test

use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Command, Stdio};

fn coli(args: &[&str], cflags: Option<&str>) -> (String, String, Option<i32>) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.args(args).env("COLIBRI_NO_WINDOW", "3").current_dir(env!("CARGO_MANIFEST_DIR"));
    if let Some(f) = cflags {
        c.env("COLIBRI_CFLAGS", f);
    }
    // an answer for each `ask`
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = p.stdin.take().unwrap().write_all(&b"20\n".repeat(50));
    let o = p.wait_with_output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).expect("the output is correct UTF-8");
    (text(o.stdout), text(o.stderr), o.status.code())
}

fn programs() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ok");
    let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "coli")).collect();
    v.sort();
    assert!(!v.is_empty());
    v
}

fn run_all(cflags: Option<&str>) {
    let mut bad = vec![];
    for p in programs() {
        let tmp = std::env::temp_dir().join(format!("colibri-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let (out, err, code) = coli(&["run", p.to_str().unwrap(), tmp.to_str().unwrap(), "é b"], cflags);
        let want = p.with_extension("out");
        if std::env::var_os("BLESS").is_some() && cflags.is_none() {
            std::fs::write(&want, &out).unwrap();
        }
        if code != Some(0) || !err.is_empty() || out != std::fs::read_to_string(&want).unwrap_or_default() {
            bad.push(format!("{} (exit {code:?})\n{err}\n{out}", p.display()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

#[test]
fn programs_work() {
    run_all(None);
}

#[test]
fn programs_work_under_torture() {
    run_all(Some("-DGC_TORTURE=13 -fsanitize=undefined -fno-sanitize-recover=all"));
}

#[test]
fn mistakes_are_explained() {
    let all = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/errors.txt")).unwrap();
    let ok = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ok").to_str().unwrap().replace('\\', "/");
    let mut bad = vec![];
    for (i, case) in all.split("===\n").enumerate() {
        let (src, want) = case.split_once("---\n").unwrap();
        let f = std::env::temp_dir().join(format!("colibri-err-{}-{i}.coli", std::process::id()));
        std::fs::write(&f, src.replace("TESTS", &ok)).unwrap();
        let (_, err, code) = coli(&["run", f.to_str().unwrap()], None);
        std::fs::remove_file(&f).unwrap();
        // "Error in file, line 3: message" (before running) or "Error on line 3: message" (while running)
        let first = err.lines().next().unwrap_or("");
        let mut got = first.find("line ").map_or(first, |p| &first[p..]).to_string() + "\n";
        if let Some(h) = err.lines().find(|l| l.starts_with("Hint")) {
            got += &format!("{h}\n");
        }
        let fits = match want.trim().strip_suffix('*') {
            Some(start) => got.starts_with(start),
            None => got.trim() == want.trim(),
        };
        if !fits || code != Some(1) {
            bad.push(format!("--- program\n{src}--- wanted\n{want}--- got (exit {code:?})\n{got}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The page in the browser does this loop, so it can't be in tests/ok.
#[test]
fn a_loop_to_the_biggest_number_stops() {
    let f = std::env::temp_dir().join(format!("colibri-big-{}.coli", std::process::id()));
    let code = "func turns(a, b)\n    n = 0\n    for i in a to b\n        n += 1\n    return n\nprint(turns(1, 3), turns(9223372036854775806, 9223372036854775807))\n";
    std::fs::write(&f, code).unwrap();
    let (out, err, _) = coli(&["run", f.to_str().unwrap()], None);
    std::fs::remove_file(&f).unwrap();
    assert!(out.is_empty() && err.contains("line 3: this whole number is too big"), "{out}{err}");
}

#[test]
fn examples_of_the_docs_work() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut n = 0;
    for doc in ["README.md", "GUIDE.md", "GUIDE.fr.md"] {
        let text = std::fs::read_to_string(root.join(doc)).unwrap();
        for part in text.split("```python coli\n") /* GitHub colors it like Python */.skip(1) {
            n += 1;
            let f = std::env::temp_dir().join(format!("colibri-doc-{}-{n}.coli", std::process::id()));
            let code = part.split("```").next().unwrap();
            std::fs::write(&f, code).unwrap();
            let (_, err, exit) = coli(&["run", f.to_str().unwrap()], None);
            std::fs::remove_file(&f).unwrap();
            assert!(exit == Some(0), "{doc}:\n{code}\n{err}");
        }
    }
    assert!(n > 8);
}
