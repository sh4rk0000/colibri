//! `coli build --web`: the programs of tests/ok must print the same thing in a web page. They run
//! in the engine of a browser without a window: node, or the one that every Mac has. Without an
//! engine or without Zig, these tests do nothing, except on GitHub, that has both.

mod limit;

use std::path::{Path, PathBuf};
use std::process::Command;

const JSC: &str = "/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}
fn may_skip(there: bool) -> bool {
    assert!(there || std::env::var_os("GITHUB_ACTIONS").is_none(), "GitHub has node and Zig");
    there
}
fn engine() -> Option<Command> {
    let node = Command::new("node").arg("--version").output().is_ok_and(|o| o.status.success());
    let mut c = Command::new(if node { "node" } else { JSC });
    c.arg(root().join("tests/page.js")).current_dir(root());
    if !node {
        c.arg("--");
    }
    may_skip(node || Path::new(JSC).exists()).then_some(c)
}
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("colibri-page-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
/// What `coli build --web` says, and if it worked. None without Zig.
fn build(args: &[&str], cflags: &str) -> Option<(bool, String)> {
    let o = Command::new(env!("CARGO_BIN_EXE_coli")).args(["build", "--web"]).args(args).env("COLIBRI_CFLAGS", cflags).current_dir(root()).output().unwrap();
    let text = String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap();
    may_skip(!text.contains("zig is missing")).then_some((o.status.success(), text))
}
fn play(mut engine: Command, page: &Path, images: &str, more: &[String]) -> String {
    let o = engine.arg(page).arg(images).args(more).output().unwrap();
    String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap()
}

#[test]
fn programs_work_in_a_page() {
    let _limit = limit::start();
    if engine().is_none() {
        return;
    }
    let dir = folder("all");
    let mut all: Vec<PathBuf> = std::fs::read_dir(root().join("tests/ok")).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "coli")).collect();
    all.sort();
    let mut parts: Vec<String> = std::fs::read_dir(root().join("tests/ok/parts")).unwrap().map(|f| format!("+tests/ok/parts/{}", f.unwrap().file_name().to_str().unwrap())).collect();
    parts.extend(["/tmp/room".into(), "é b".into()]);
    let check = |p: &PathBuf| {
        let name = p.file_stem().unwrap().to_str().unwrap();
        // a page has no connections, and less room for functions that call themselves
        if ["module_net", "module_site", "parallel_often"].contains(&name) {
            return None;
        }
        let page = dir.join(name).with_extension("html");
        // the memory is cleaned each time that it is possible, and what is freed becomes garbage
        let (fine, said) = build(&[p.to_str().unwrap(), "-o", page.to_str().unwrap()], "-DGC_TORTURE")?;
        if !fine {
            return Some(format!("{name}\n{said}"));
        }
        let keys = p.with_extension("keys");
        let got = play(engine()?, &page, if keys.exists() { keys.to_str().unwrap() } else { "3" }, &parts);
        let want = std::fs::read_to_string(p.with_extension("out")).unwrap();
        (got.trim_end() != want.trim_end()).then(|| {
            let at = got.lines().zip(want.lines()).position(|(a, b)| a != b).unwrap_or(0);
            format!("{name}, line {}\n  here: {}\n  real: {}", at + 1, got.lines().nth(at).unwrap_or(""), want.lines().nth(at).unwrap_or(""))
        })
    };
    let bad: Vec<String> = std::thread::scope(|s| {
        let some: Vec<_> = (0..4).map(|k| { let (all, check) = (&all, &check); s.spawn(move || all.iter().skip(k).step_by(4).filter_map(check).collect::<Vec<_>>()) }).collect();
        some.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    std::fs::remove_dir_all(dir).unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

#[test]
fn the_page_has_the_files_of_the_program() {
    let _limit = limit::start();
    let dir = folder("files");
    let write = |name: &str, text: &str| {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write("words.txt", "one\ntwo");
    write("levels/1.txt", "first");
    write("levels/more/2.txt", "second");
    write("levels/.hidden", "no");
    write("best.txt", "mine");
    write("secret.txt", "no");
    write("extra/a.txt", "extra");
    let program = "n = 1\nprint(read_file(\"words.txt\").lines(), read_file(\"levels/{n}.txt\"), read_file(\"levels/more/2.txt\"))
print(file_exists(\"best.txt\"), list_files(\"levels\"), list_files(\"extra\"))\nwrite_file(\"best.txt\", 12)\nprint(read_file(\"best.txt\"))\n";
    write("game.coli", program);
    let (file, page) = (dir.join("game.coli"), dir.join("game.html"));
    if let Some((fine, said)) = build(&[file.to_str().unwrap(), "--with", "extra"], "") {
        assert!(fine && said.contains(" with extra/a.txt, levels/1.txt, levels/more/2.txt, words.txt\n") && said.contains("writes it: best.txt"), "{said}");
        let text = std::fs::read_to_string(&page).unwrap();
        assert!(text.len() < 200_000 && !text.contains("src=") && !text.contains("http"), "{}", text.len());
        if let Some(e) = engine() {
            assert_eq!(play(e, &page, "3", &[]).trim(), "[\"one\", \"two\"] first second\nfalse [\"1.txt\", \"more\"] [\"a.txt\"]\n12");
        }
        let (fine, said) = build(&[file.to_str().unwrap(), "--with", "nothing.png"], "").unwrap();
        assert!(!fine && said.starts_with("Error: there is no \"nothing.png\" next to"), "{said}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A project of somebody else can have links to private files, and a page is for everybody.
#[cfg(unix)]
#[test]
fn links_are_not_in_the_page() {
    let _limit = limit::start();
    let dir = folder("links");
    let link = |to: &str, name: &str| std::os::unix::fs::symlink(to, dir.join(name)).unwrap();
    std::fs::create_dir_all(dir.join("game/levels")).unwrap();
    std::fs::write(dir.join("private.txt"), "my key").unwrap();
    std::fs::write(dir.join("game/levels/1.txt"), "first").unwrap();
    std::fs::write(dir.join("game/game.coli"), "print(read_file(\"best.txt\"), read_file(\"near.txt\"), list_files(\"levels/\"))\n").unwrap();
    link("../private.txt", "game/best.txt");
    link("levels/1.txt", "game/near.txt");
    link("../../private.txt", "game/levels/2.txt");
    link("..", "game/levels/up");
    if let Some((fine, said)) = build(&[dir.join("game/game.coli").to_str().unwrap()], "") {
        assert!(fine && said.contains(" with levels/1.txt, near.txt\nnot inside, because these are links to other places: best.txt, levels/2.txt, levels/up\n"), "{said}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_folder_can_take_the_place_of_a_file() {
    let _limit = limit::start();
    let dir = folder("place");
    let program = "write_file(\"a\", 1)\ndelete_file(\"a\")\nmake_folder(\"a\")\nwrite_file(\"a/b\", 2)\nprint(list_files(\".\"), list_files(\"a\"))\n";
    std::fs::write(dir.join("a.coli"), program).unwrap();
    if build(&[dir.join("a.coli").to_str().unwrap()], "").is_some_and(|b| b.0) {
        if let Some(e) = engine() {
            assert_eq!(play(e, &dir.join("a.html"), "3", &[]).trim(), "[\"a\"] [\"b\"]");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_a_page_cannot_do_is_explained() {
    let _limit = limit::start();
    let dir = folder("no");
    let file = dir.join("talk.coli");
    for (program, line) in [("import net\nprint(1)\nfunc go()\n    return net.connect(\"a\", 1)\ngo()\n", 4), ("import web\nsite = web.serve(8000)\n", 2)] {
        std::fs::write(&file, program).unwrap();
        if let Some((fine, said)) = build(&[file.to_str().unwrap()], "") {
            assert!(!fine && said.contains(&format!("line {line}: a web page can't open connections")), "{said}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn deep_calls_and_the_examples() {
    let _limit = limit::start();
    let Some(_) = engine() else { return };
    let dir = folder("deep");
    let (file, page) = (dir.join("deep.coli"), dir.join("deep.html"));
    let program = "func deep(n, l)\n    if n < 0\n        return 0\n    for x in l\n        n += x\n    return deep(n + 1, l) + 1
func slow(n)\n    if n < 0\n        return 0\n    if n % 1000 == 0\n        wait(0)\n    return slow(n + 1) + 1
for i in 1 to 2\n    try\n        print(deep(1, [1, 2]))\n    catch e\n        print(e)\n    try\n        print(slow(1))\n    catch e\n        print(e)\nprint(deep(1, [1]))\n";
    std::fs::write(&file, program).unwrap();
    let why = "a function calls itself too many times without stopping\n";
    if build(&[file.to_str().unwrap()], "").is_some_and(|b| b.0) {
        assert_eq!(play(engine().unwrap(), &page, "3", &[]), format!("ERROR Error on line 1: {why}\n{}", why.repeat(4)));
        for name in ["flappy", "calculator", "nectar/nectar"] {
            assert!(build(&[&format!("examples/{name}.coli"), "-o", page.to_str().unwrap()], "").unwrap().0);
            assert_eq!(play(engine().unwrap(), &page, "20", &[]).trim(), "", "{name}");
            assert!(std::fs::metadata(&page).unwrap().len() < 520_000);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
