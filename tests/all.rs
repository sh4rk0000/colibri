//! `cargo test`: runs every program of tests/ok (normally, then in "torture" mode where
//! memory is cleaned all the time), and every wrong program of tests/errors.txt.
//! To accept new results: BLESS=1 cargo test

mod limit;

use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Command, Stdio};

/// Programs made by another version of coli will never be used again.
fn fresh_cache() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let cache = PathBuf::from(std::env::var_os("COLIBRI_CACHE").expect("set in .cargo/config.toml"));
        let version = format!("{:?}", std::fs::metadata(env!("CARGO_BIN_EXE_coli")).unwrap().modified().unwrap());
        let mark = cache.join("version");
        if std::fs::read_to_string(&mark).ok().as_ref() != Some(&version) {
            let _ = std::fs::remove_dir_all(cache.join("run"));
            std::fs::create_dir_all(&cache).unwrap();
            std::fs::write(mark, version).unwrap();
        }
    });
}

fn coli(args: &[&str], cflags: Option<&str>) -> (String, String, Option<i32>) {
    fresh_cache();
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    // 3 images without a window, or what the user does in it (see game_play in included/game.c)
    let keys = Path::new(args[1]).with_extension("keys");
    let keys = if keys.exists() { keys.into() } else { std::ffi::OsString::from("3") };
    c.args(args).env("COLIBRI_NO_WINDOW", keys).current_dir(env!("CARGO_MANIFEST_DIR"));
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
    // one folder for each kind of test: they run at the same time and make the same files
    let tmp = std::env::temp_dir().join(format!("colibri-test-{}-{}", std::process::id(), cflags.is_some()));
    std::fs::create_dir_all(&tmp).unwrap();
    for p in programs() {
        let (out, err, code) = coli(&["run", p.to_str().unwrap(), tmp.to_str().unwrap(), "é b"], cflags);
        let want = p.with_extension("out");
        if std::env::var_os("BLESS").is_some() && cflags.is_none() {
            std::fs::write(&want, &out).unwrap();
        }
        if code != Some(0) || !err.is_empty() || out != std::fs::read_to_string(&want).unwrap_or_default() {
            bad.push(format!("{} (exit {code:?})\n{err}\n{out}", p.display()));
        }
    }
    std::fs::remove_dir_all(&tmp).unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

#[test]
fn programs_work() {
    let _limit = limit::start();
    run_all(None);
}

#[test]
fn programs_work_under_torture() {
    let _limit = limit::start();
    run_all(Some("-DGC_TORTURE=13 -fsanitize=undefined -fno-sanitize-recover=all"));
}

#[test]
fn parallel_works_with_any_number_of_cores() {
    let _limit = limit::start();
    fresh_cache();
    for name in ["parallel", "parallel_often"] {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ok").join(name);
        for cores in ["1", "2", "3", "64"] {
            let o = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg(file.with_extension("coli")).env("COLIBRI_CORES", cores).output().unwrap();
            assert!(o.status.success(), "{name}, {cores} cores: {}", String::from_utf8_lossy(&o.stderr));
            assert!(o.stdout == std::fs::read(file.with_extension("out")).unwrap(), "{name}, {cores} cores");
        }
    }
}

/// A game makes a few of them in every picture: the memory of one must serve for the next.
#[cfg(unix)]
#[test]
fn parallel_does_not_eat_the_memory() {
    let _limit = limit::start();
    extern "C" {
        fn wait4(pid: i32, status: *mut i32, options: i32, usage: *mut [i64; 32]) -> i32;
    }
    let f = Path::new(env!("CARGO_TARGET_TMPDIR")).join("memory.coli");
    let program = "\
func band(n)
    l = [n] * 3000
    words = [\"{n + k}\" for k in 1 to 20]
    return l + [len(words)]
func big(n)
    return len([n * k for k in 1 to 20000])
for i in 1 to 3000
    a = parallel [\"{i} {n}\" for n in 1 to 10]
    b = parallel [band(n) for n in 1 to 8]
    c = parallel [big(n) for n in 1 to 8]
";
    std::fs::write(&f, program).unwrap();
    assert_eq!(coli(&["run", f.to_str().unwrap()], None), (String::new(), String::new(), Some(0)));
    for cores in ["1", "8", "32"] {
        // it is compiled already, so this process becomes the program itself
        let p = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg(&f).env("COLIBRI_CORES", cores).spawn().unwrap();
        let (mut status, mut usage) = (0, [0; 32]);
        assert_eq!(unsafe { wait4(p.id() as i32, &mut status, 0, &mut usage) }, p.id() as i32);
        // after two times: the most memory that it had, in bytes on a Mac, in KB elsewhere
        let mb = usage[4] / if cfg!(target_os = "macos") { 1 << 20 } else { 1 << 10 };
        println!("{cores} cores: {mb} MB");
        assert!(status == 0 && mb > 0 && mb < 300, "{cores} cores: {mb} MB, status {status}");
    }
    std::fs::remove_file(&f).unwrap();
}

/// Not on Windows, where zig would prepare its C libraries again for this empty cache.
#[cfg(not(windows))]
#[test]
fn the_cache_survives_everything() {
    let _limit = limit::start();
    let dir = std::env::temp_dir().join(format!("colibri-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = |n: usize| dir.join(format!("{n}.coli"));
    let run = |n: usize| {
        let f = source(n);
        if !f.exists() {
            std::fs::write(&f, format!("print(\"number {n}\")")).unwrap();
        }
        let o = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg(&f).env("COLIBRI_CACHE", dir.join("cache")).output().unwrap();
        assert!(o.status.success() && o.stderr.is_empty() && o.stdout == format!("number {n}\n").as_bytes(), "number {n}: {o:?}");
    };
    let files = |sub: &str| -> Vec<PathBuf> { std::fs::read_dir(dir.join("cache").join(sub)).unwrap().map(|f| f.unwrap().path()).collect() };
    // many at the same time, some with the same program, from an empty cache. The programs are written
    // before: one that is read while it is being written again is empty, and prints nothing
    (0..6).for_each(|n| std::fs::write(source(n), format!("print(\"number {n}\")")).unwrap());
    std::thread::scope(|s| {
        for i in 0..16 {
            s.spawn(move || run(i % 6));
        }
    });
    assert_eq!((files("run").len(), files("work").len()), (6, 0));
    // files cut in the middle, empty, or gone
    let parts = files("runtime");
    assert!(parts.iter().any(|p| p.extension().is_some_and(|e| e == "pch")), "{parts:?}");
    for (n, p) in parts.iter().enumerate() {
        std::fs::write(p, &std::fs::read(p).unwrap()[..3000]).unwrap();
        run(10 + n);
        std::fs::write(p, "").unwrap();
        run(20 + n);
        let _ = std::fs::remove_file(p);
        run(30 + n);
    }
    for p in files("run") {
        std::fs::write(p, "").unwrap();
    }
    run(0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn mistakes_are_explained() {
    let _limit = limit::start();
    let all = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/errors.txt")).unwrap();
    let ok = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ok").to_str().unwrap().replace('\\', "/");
    let mut bad = vec![];
    for (i, case) in all.split("===\n").enumerate() {
        let (src, want) = case.split_once("---\n").unwrap();
        let f = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("err-{i}.coli"));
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

#[test]
fn examples_of_the_docs_work() {
    let _limit = limit::start();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut n = 0;
    for doc in ["README.md", "README.fr.md", "GUIDE.md", "GUIDE.fr.md"] {
        let text = std::fs::read_to_string(root.join(doc)).unwrap();
        for part in text.split("```python coli\n") /* GitHub colors it like Python */.skip(1) {
            n += 1;
            let f = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("doc-{n}.coli"));
            let code = part.split("```").next().unwrap();
            std::fs::write(&f, code).unwrap();
            let (_, err, exit) = coli(&["run", f.to_str().unwrap()], None);
            std::fs::remove_file(&f).unwrap();
            assert!(exit == Some(0), "{doc}:\n{code}\n{err}");
        }
    }
    assert!(n > 8);
}

#[test]
fn the_3d_game_starts() {
    let _limit = limit::start();
    let (_, err, code) = coli(&["run", "examples/nectar/nectar.coli"], None);
    assert!(code == Some(0) && err.is_empty(), "{code:?} {err}");
}

/// A picture of a few bytes that asks for 1 GB.
#[test]
fn huge_pictures_are_refused() {
    let _limit = limit::start();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x40\0\0\0\x40\0\x01\0\0\0\0\0\0\0\0".to_vec();
    let jpeg = b"\xff\xd8\xff\xc0\0\x0b\x08\x40\0\x40\0\x01\x01\x11\0\xff\xd9".to_vec();
    for (name, bytes) in [("huge.png", png), ("huge.jpg", jpeg)] {
        std::fs::write(dir.join(name), [bytes, vec![0; 40000]].concat()).unwrap();
        let program = format!("import game\ngame.open(\"a\", 9, 9)\nprint(game.image_width(\"{}\"))\n", dir.join(name).to_str().unwrap().replace('\\', "/"));
        std::fs::write(dir.join("huge.coli"), program).unwrap();
        let (_, err, code) = coli(&["run", dir.join("huge.coli").to_str().unwrap()], None);
        assert!(code == Some(1) && err.contains("it is too big: 64 million points at most"), "{name}: {err}");
    }
}

/// Each `elif` is inside the one before it, and the C compiler has a limit for that.
#[test]
fn a_very_long_elif() {
    let _limit = limit::start();
    let dir = std::env::temp_dir().join(format!("colibri-elif-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let program = |tests: usize| {
        let pad = |n: usize| "    ".repeat(n);
        let mut t = String::from("x = 500\n");
        t.extend((0..150).map(|i| format!("{}if x > {i}\n", pad(i)))); // in many blocks, that count too
        t.extend((0..tests).map(|i| format!("{0}{1} x == {i}\n{0}    print(\"found {i}\")\n", pad(150), if i == 0 { "if" } else { "elif" })));
        let f = dir.join(format!("a{tests}.coli"));
        std::fs::write(&f, t).unwrap();
        coli(&["run", f.to_str().unwrap()], None)
    };
    assert_eq!(program(501), ("found 500\n".into(), String::new(), Some(0)));
    let (out, err, code) = program(502);
    assert!(out.is_empty() && code == Some(1) && err.contains("line 1154: too many `elif` in a row"), "{err}");
    assert!(err.ends_with("Hint: use a `match`, a map, or several functions\n"), "{err}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The stack isn't endless, and the C compiler needs minutes for a function that puts too much on it.
#[test]
fn a_function_with_many_small_things() {
    let _limit = limit::start();
    let dir = std::env::temp_dir().join(format!("colibri-many-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let on_the_stack = |variables: usize| {
        let list = |f: &dyn Fn(usize) -> String| (0..16).map(f).collect::<Vec<_>>();
        let fields = list(&|i| format!("    x{i} = {i}\n")).concat();
        let sums = list(&|i| format!("x{i} + o.x{i}")).join(", ");
        let mut t = format!("thing V\n{fields}    func plus(o)\n        return V({sums})\nfunc many(o)\n    v0 = o\n    v1 = o.plus(o)\n");
        t.extend((2..=variables).map(|i| format!("    v{i} = v1.plus(o)\n")));
        t += &format!("    return v{variables}.x1\nprint(many(V()))\n");
        let f = dir.join(format!("a{variables}.coli"));
        std::fs::write(&f, t).unwrap();
        let f = f.to_str().unwrap();
        assert_eq!(coli(&["run", f], None), ("3\n".into(), String::new(), Some(0)));
        coli(&["c", f], None).0.lines().filter(|l| l.starts_with("struct Thing0 u")).count()
    };
    assert!(on_the_stack(20) >= 20);
    assert!(on_the_stack(400) * 16 < 1100);
    std::fs::remove_dir_all(dir).unwrap();
}
