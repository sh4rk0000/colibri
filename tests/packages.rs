//! `coli add` and `coli remove`, with a small copy of GitHub made here.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// Answers with these pages, until the end of the tests.
fn serve(pages: HashMap<String, Vec<u8>>) -> String {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", door.local_addr().unwrap());
    let pages = Arc::new(pages);
    std::thread::spawn(move || {
        for c in door.incoming() {
            let (mut c, pages) = (c.unwrap(), pages.clone());
            std::thread::spawn(move || {
                let mut lines = BufReader::new(c.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
                let page = pages.get(first.split(' ').nth(1).unwrap());
                let state = if page.is_some() { "200 OK" } else { "404 Not Found" };
                let body = page.cloned().unwrap_or_default();
                write!(c, "HTTP/1.1 {state}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                c.write_all(&body).unwrap();
            });
        }
    });
    address
}

struct Hub {
    dir: PathBuf,
    pages: HashMap<String, Vec<u8>>,
}
impl Hub {
    fn put(&mut self, place: &str, names: &[(&str, char)], make: impl Fn(&Path, char)) {
        let mut refs = String::from("001e# service=git-upload-pack\n0000");
        for (i, (name, id)) in names.iter().enumerate() {
            let commit = id.to_string().repeat(40);
            refs += &format!("0155{commit} {name}{}\n", if i == 0 { "\0multi_ack symref=HEAD:refs/heads/main" } else { "" });
            if self.pages.contains_key(&format!("/{place}/tar.gz/{commit}")) {
                continue;
            }
            let work = self.dir.join(format!("{}-{id}", place.replace('/', "-")));
            let top = work.join(format!("top-{commit}"));
            std::fs::create_dir_all(&top).unwrap();
            make(&top, *id);
            let ok = Command::new("tar").current_dir(&work).args(["-czf", "all.tgz", &format!("top-{commit}")]).status().unwrap();
            assert!(ok.success());
            self.pages.insert(format!("/{place}/tar.gz/{commit}"), std::fs::read(work.join("all.tgz")).unwrap());
        }
        self.pages.insert(format!("/{place}.git/info/refs?service=git-upload-pack"), refs.into_bytes());
    }
}
fn write(p: PathBuf, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap().flatten() {
        if f.path().is_dir() {
            copy(&f.path(), &to.join(f.file_name()));
        } else {
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }
}

#[test]
fn packages() {
    let dir = std::env::temp_dir().join(format!("colibri-packages-{}", std::process::id()));
    let home = dir.join("my game");
    std::fs::create_dir_all(&home).unwrap();
    let mut hub = Hub { dir: dir.clone(), pages: HashMap::new() };
    hub.put("sh4rk0000/colibri", &[("HEAD", 'a')], |d, _| {
        copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("packages"), &d.join("packages"));
    });
    // two versions; it needs another package, and has files that must stay out
    let names = [("HEAD", 'b'), ("refs/heads/main", 'b'), ("refs/tags/v1", 'd'), ("refs/tags/v1^{}", 'c'), ("refs/heads/old", 'c')];
    hub.put("bob/coli-hello", &names, |d, id| {
        write(d.join("hello.coli"), &format!("import tiny\nuse \"parts/more\"\nfunc hi(n)\n    print(\"{id} hi {{n}} {{tiny.one()}} {{two()}}\")\n"));
        write(d.join("parts/more.coli"), "func two()\n    return 2\n");
        write(d.join("packages.txt"), "# needs\nann/tiny\n");
        write(d.join("run.sh"), "echo bad");
        write(d.join("packages/evil/evil.coli"), "print(\"bad\")");
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/hosts", d.join("link.coli")).unwrap();
    });
    hub.put("ann/tiny", &[("HEAD", 'e')], |d, _| write(d.join("tiny.coli"), "func one()\n    return 1\n"));
    hub.put("eve/hello", &[("HEAD", 'f')], |d, _| write(d.join("hello.coli"), "x = 1\n"));
    hub.put("eve/nothing", &[("HEAD", 'f')], |d, _| write(d.join("README.md"), "no"));
    #[cfg(unix)]
    hub.put("eve/link", &[("HEAD", 'f')], |d, _| {
        write(d.join("real.txt"), "secret");
        std::os::unix::fs::symlink("real.txt", d.join("link.coli")).unwrap();
        std::os::unix::fs::symlink("/", d.join("out")).unwrap();
    });
    let address = serve(std::mem::take(&mut hub.pages));

    let coli = |args: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
        let o = c.args(args.split(' ')).current_dir(&home).env("COLIBRI_GITHUB", &address).output().unwrap();
        let text = String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap();
        (o.status.success(), text.replace("\r\n", "\n"))
    };
    let good = |args: &str, want: &str| {
        let (ok, text) = coli(args);
        assert!(ok && text.contains(want), "coli {args}\n{text}");
    };
    let bad = |args: &str, want: &str| {
        let (ok, text) = coli(args);
        assert!(!ok && text.contains(want), "coli {args}\n{text}");
        let left: Vec<_> = std::fs::read_dir(home.join("packages")).into_iter().flatten().flatten().map(|f| f.file_name()).collect();
        assert!(!left.iter().any(|f| f.to_string_lossy().starts_with('.')), "{left:?}");
    };
    let list = || std::fs::read_to_string(home.join("packages.txt")).unwrap_or_default();

    good("add table", "import table");
    write(home.join("a.coli"), "import table\ntable.show([[\"x\"]])\n");
    good("run a.coli", "│ x │");
    good("add table", "already the newest");

    good("add bob/coli-hello@v1", "added hello");
    write(home.join("b.coli"), "import hello\nhello.hi(\"Zoe\")\n");
    good("run b.coli", "c hi Zoe 1 2"); // the commit behind the tag, not the tag itself
    assert!(list().contains(&format!("bob/coli-hello@v1 {}", "c".repeat(40))) && list().contains(&format!("ann/tiny {}", "e".repeat(40))));
    good("add https://github.com/bob/coli-hello", "added hello");
    good("run b.coli", "b hi Zoe 1 2");
    good("add bob/coli-hello@old", "added hello");
    good("run b.coli", "c hi Zoe 1 2");
    for f in ["run.sh", "link.coli", "packages"] {
        assert!(home.join("packages/hello/hello.coli").exists() && home.join("packages/hello").join(f).symlink_metadata().is_err(), "{f}");
    }

    // somebody else gets the program with only packages.txt: same versions
    let before = list();
    std::fs::remove_dir_all(home.join("packages")).unwrap();
    good("add", "added tiny");
    good("add", "already there");
    good("run b.coli", "c hi Zoe 1 2");
    assert_eq!(before, list());

    bad("add eve/hello", "there is already a package `hello`, from bob/coli-hello");
    bad("add eve/nothing", "not a Colibri package");
    bad("add eve/gone", "eve/gone doesn't exist on GitHub");
    bad("add nobody/here", "nobody/here doesn't exist on GitHub");
    bad("add bob/coli-hello@v9", "has no version `v9`");
    bad("add unknown", "no official package `unknown`");
    #[cfg(unix)]
    {
        bad("add eve/link", "not a Colibri package");
        bad("add eve/link/out/etc", "not a Colibri package");
    }
    for wrong in ["../x", "a/../b", "a/b/..", "a b/c", "a/b?x", "-o/x", "a/coli-", "a/-", "a/b@../x", "a//b", "a/1x", "@v1", "a/b@"] {
        let o = Command::new(env!("CARGO_BIN_EXE_coli")).args(["add", wrong]).current_dir(&home).env("COLIBRI_GITHUB", &address).output().unwrap();
        assert!(!o.status.success() && home.join("packages/hello").exists(), "{wrong}");
    }
    assert_eq!(before, list());
    write(home.join("packages/mine/mine.coli"), "x = 1\n");
    bad("add ann/mine", "doesn't exist on GitHub");
    bad("remove mine", "not in packages.txt");
    bad("remove", "which package?");

    good("remove hello", "removed hello");
    assert!(!home.join("packages/hello").exists() && !list().contains("hello") && home.join("packages/mine/mine.coli").exists());
    good("remove tiny table", "removed table");
    assert!(!home.join("packages.txt").exists());
    std::fs::remove_dir_all(dir).unwrap();
}
