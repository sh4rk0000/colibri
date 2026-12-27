//! The programs of tests/ok must print the same thing here as with the real Colibri, and the
//! wrong programs of tests/errors.txt must give the same errors.

use colibri_playground::{play, run::{Game, World}};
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
    fn game(&mut self, _: &str, _: Game) -> Result<(f64, Vec<String>), String> {
        Err("no window here".into())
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
        if p.extension().is_none_or(|e| e != "coli") || ["files", "folders", "module_game", "module_input", "module_ui", "module_net", "module_site", "module_store", "parallel", "parallel_often", "memory", "packages_tiles"].contains(&name.as_str()) {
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

/// The same again, with every message in French.
#[test]
fn mistakes_in_french() {
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "mistakes"]).env("COLIBRI_LANG", "fr").output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
}
#[test]
fn mistakes() {
    let in_french = std::env::var("COLIBRI_LANG").is_ok_and(|l| l == "fr");
    let french = std::fs::read_to_string(root().join("tests/errors.fr.txt")).unwrap();
    let mut french = french.split("===\n").map(|c| c.split_once("---\n").unwrap().1);

    let all = std::fs::read_to_string(root().join("tests/errors.txt")).unwrap();
    let ok = root().join("tests/ok").canonicalize().unwrap().to_str().unwrap().replace('\\', "/");
    let mut bad = vec![];
    for (i, case) in all.split("===\n").enumerate() {
        let (src, english) = case.split_once("---\n").unwrap();
        let translated = french.next().expect("tests/errors.fr.txt has every mistake");
        let want = if in_french { translated } else { english };
        if english.contains("made outside of it") {
            continue; // only with several cores
        }
        let f = std::env::temp_dir().join(format!("colibri-play-{}-{i}.coli", std::process::id()));
        std::fs::write(&f, src.replace("TESTS", &ok)).unwrap();
        let (code, _, error) = start(f.clone());
        std::fs::remove_file(f).unwrap();
        let error = error.replace(&std::env::temp_dir().join("").display().to_string(), "");
        let first = error.lines().next().unwrap_or("");
        let mut got = first.find(if in_french { "ligne " } else { "line " }).map_or(first, |p| &first[p..]).to_string() + "\n";
        if let Some(h) = error.lines().find(|l| l.starts_with(if in_french { "Conseil" } else { "Hint" })) {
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
