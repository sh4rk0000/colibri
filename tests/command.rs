//! What `coli` says to somebody who makes a mistake, and the first program of `coli new`.

mod limit;

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn commands() {
    let _limit = limit::start();
    let dir = std::env::temp_dir().join(format!("colibri-command-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let coli = |args: &str| {
        let args = args.split(' ').filter(|a| !a.is_empty()).map(|a| a.replace('_', " "));
        let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
        let mut p = c.args(args).current_dir(&dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = p.stdin.take().unwrap().write_all(b"Zoe\n");
        let o = p.wait_with_output().unwrap();
        let text = String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap();
        (o.status.success(), text.replace("\r\n", "\n").replace('\\', "/"))
    };
    let bad = |args: &str, want: &str| {
        let (ok, text) = coli(args);
        assert!(!ok && text == format!("Error: {want}\n"), "coli {args}\n{text}");
    };
    let good = |args: &str, want: &str| {
        let (ok, text) = coli(args);
        assert!(ok && text.contains(want), "coli {args}\n{text}");
    };
    good("", "coli new hello");
    assert_eq!(coli(""), coli("help"));
    assert_eq!(coli(""), coli("run --help"));
    bad("run", "which file?\nHint: coli run app.coli   (no program yet? coli new app)");
    bad("new", "which name?\nHint: coli new hello");
    bad("new a/b", "`a/b` can't be the name of a program\nHint: use letters, digits, - and _, for example: coli new hello");
    good("new game", "coli run game.coli");
    bad("new game", "game already exists here\nHint: choose another name");
    good("check game/game.coli", "No mistakes found.");
    good("tidy --check game", "already tidy");
    good("run game/game.coli", "Hello Zoe!");
    good("new my_game", "cd \"my game\"\n  coli run \"my game.coli\"");
    bad("run game", "game is a folder, not a program\nHint: coli run game/game.coli");
    bad("game", "game is a folder, not a program\nHint: coli run game/game.coli");
    bad("check my_game", "my game is a folder, not a program\nHint: coli check \"my game/my game.coli\"");

    std::fs::copy(dir.join("game/game.coli"), dir.join("zoo.coli")).unwrap();
    std::fs::copy(dir.join("game/game.coli"), dir.join("bird.coli.txt")).unwrap();
    bad("check", "which file?\nHint: coli check zoo.coli");
    bad("zoe.coli", "the file zoe.coli doesn't exist\nHint: did you mean zoo.coli?");
    bad("run zoo", "zoo doesn't end with .coli\nHint: coli run zoo.coli");
    bad("zoo", "zoo doesn't end with .coli\nHint: coli run zoo.coli");
    bad("run bird.coli", "the file bird.coli doesn't exist\nHint: its name is bird.coli.txt: remove the .txt at the end");
    bad("run bird.coli.txt", "bird.coli.txt ends with .txt\nHint: rename it bird.coli");
    bad("run something.coli", "the file something.coli doesn't exist\nHint: there is zoo.coli");
    bad("run nowhere/a.coli", "the file nowhere/a.coli doesn't exist\nHint: go to the folder of your program first: cd folder");
    bad("rum zoo.coli", "I don't know the command rum\nHint: did you mean coli run?");
    bad("dance", "I don't know the command dance\nHint: coli help shows them all");
    bad("build --windows", "which file?\nHint: coli build zoo.coli");
    bad("build zoo.coli --mak", "I don't know the option --mak\nHint: coli build app.coli --windows --linux --mac --web -o name");
    bad("tidy --chek zoo.coli", "I don't know the option --chek\nHint: coli tidy --check app.coli");

    // a file with the name of a module: the closest name comes first
    std::fs::write(dir.join("net.coli"), "x = 1\n").unwrap();
    std::fs::write(dir.join("zoo.coli"), "import net\nnet.conect(\"a\", 1)\n").unwrap();
    assert!(coli("check zoo.coli").1.contains("Hint: did you mean `net.connect`?"));
    std::fs::write(dir.join("zoo.coli"), "import net\nnet.zzzzzz()\n").unwrap();
    assert!(coli("check zoo.coli").1.contains("Hint: for your own file net.coli, write: import \"./net\""));

    // letters that are not UTF-8
    #[cfg(unix)]
    {
        let odd = <std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(b"\xffa.coli");
        let o = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg(odd).output().unwrap();
        assert_eq!(String::from_utf8(o.stderr).unwrap(), "Error: \u{fffd}a.coli is not written in UTF-8\n");
    }

    // nobody reads what it says, like in `coli help | head -1`
    let mut p = Command::new(env!("CARGO_BIN_EXE_coli")).arg("help").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(p.stdout.take());
    let o = p.wait_with_output().unwrap();
    assert!(o.status.success() && o.stderr.is_empty(), "{}", String::from_utf8_lossy(&o.stderr));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Apple's tools can be there and not start: with the Intel `coli` when they are only for Apple chips, for
/// example. Then Zig does the work, and nobody hears about it.
#[cfg(target_os = "macos")]
#[test]
fn apple_tools_that_do_not_start() {
    let _limit = limit::start();
    let ours = std::env::var_os("COLIBRI_ZIG").and_then(|z| Some(std::path::PathBuf::from(z).parent()?.to_path_buf()));
    let mut path: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").unwrap()).collect();
    path.extend(ours);
    path.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("toolchain/zig")); // where .github/zig.sh puts it
    if !path.iter().any(|d| d.join("zig").is_file()) {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none(), "GitHub has Zig");
        return;
    }
    let dir = std::env::temp_dir().join(format!("colibri-apple-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // never the same program twice: it must really be compiled
    std::fs::write(dir.join("a.coli"), format!("print(\"I am {}\")\n", std::process::id())).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.arg("run").arg(dir.join("a.coli")).env_remove("COLIBRI_ZIG").env("PATH", std::env::join_paths(path).unwrap());
    let o = c.env("DEVELOPER_DIR", "/nowhere").output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap()), (format!("I am {}\n", std::process::id()), String::new()));
}
