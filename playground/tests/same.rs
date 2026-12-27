//! The programs of tests/ok must print the same thing here as with the real Colibri, and the
//! wrong programs of tests/errors.txt must give the same errors.

use colibri_playground::{play, run::World};
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Test {
    shown: String,
}
impl World for Test {
    fn out(&mut self, t: &str) {
        self.shown += t;
    }
    fn ask(&mut self) -> Option<String> {
        Some("20".into())
    }
    fn now(&mut self) -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64()
    }
    fn date(&mut self) -> String {
        "2026-12-27 12:00:00".into()
    }
    fn wait(&mut self, s: f64) {
        std::thread::sleep(std::time::Duration::from_secs_f64(s));
    }
    fn web(&mut self, _: &str, _: &str, _: &str, _: &str) -> Result<String, String> {
        Err("no web here".into())
    }
}
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}
fn start(file: PathBuf) -> (i32, String, String) {
    // a debug build needs a lot of room
    let go = move || {
        let (code, world, error) = play(&file, None, Test::default(), 7, vec![".".into(), "é b".into()]);
        (code, world.shown, error)
    };
    std::thread::Builder::new().stack_size(1 << 30).spawn(go).unwrap().join().unwrap()
}

#[test]
fn programs() {
    let mut bad = vec![];
    let mut n = 0;
    for f in std::fs::read_dir(root().join("tests/ok")).unwrap() {
        let p = f.unwrap().path();
        let name = p.file_stem().unwrap().to_str().unwrap().to_string();
        // real files, windows, network, memory and cores: only on a computer
        if p.extension().is_none_or(|e| e != "coli") || ["files", "folders", "module_game", "module_input", "module_ui", "module_net", "module_site", "module_store", "parallel", "parallel_often", "memory"].contains(&name.as_str()) {
            continue;
        }
        n += 1;
        let (code, shown, error) = start(p.clone());
        let want = std::fs::read_to_string(p.with_extension("out")).unwrap();
        if code != 0 || shown != want {
            let at = shown.lines().zip(want.lines()).position(|(a, b)| a != b).unwrap_or(0);
            let line = |t: &str| t.lines().nth(at).unwrap_or("").to_string();
            bad.push(format!("{name}: {code} {error}\nline {}\n  here: {}\n  real: {}", at + 1, line(&shown), line(&want)));
        }
    }
    assert!(n > 8 && bad.is_empty(), "{n}\n{}", bad.join("\n\n"));
}

#[test]
fn mistakes() {
    let all = std::fs::read_to_string(root().join("tests/errors.txt")).unwrap();
    let ok = root().join("tests/ok").canonicalize().unwrap().to_str().unwrap().replace('\\', "/");
    let mut bad = vec![];
    for (i, case) in all.split("===\n").enumerate() {
        let (src, want) = case.split_once("---\n").unwrap();
        if want.contains("made outside of it") {
            continue; // only with several cores
        }
        let f = std::env::temp_dir().join(format!("colibri-play-{}-{i}.coli", std::process::id()));
        std::fs::write(&f, src.replace("TESTS", &ok)).unwrap();
        let (code, _, error) = start(f.clone());
        std::fs::remove_file(f).unwrap();
        let first = error.lines().next().unwrap_or("");
        let mut got = first.find("line ").map_or(first, |p| &first[p..]).to_string() + "\n";
        if let Some(h) = error.lines().find(|l| l.starts_with("Hint")) {
            got += &format!("{h}\n");
        }
        let fits = match want.trim().strip_suffix('*') {
            Some(start) => got.starts_with(start),
            None => got.trim() == want.trim(),
        };
        if !fits || code != 1 {
            bad.push(format!("--- program\n{src}--- wanted\n{want}--- got {code}\n{got}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
