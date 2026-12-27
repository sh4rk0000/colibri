//! The extension for VS Code in editors/vscode: its words are those of the language, and its
//! own tests pass (they need a node: without one they are skipped).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const COLI: &str = env!("CARGO_BIN_EXE_coli");

/// What the suggestions don't show, because it only serves inside the module.
const HIDDEN: &[&str] = &[
    "web: ask_for(address, method, headers, data)",
    "web: Page.site",
    "web: Page.head",
    "web: Page.more",
    "web: Page.answered",
    "web: Page.waiting()",
    "web: Folder.folder",
    "web: Folder.place",
    "web: Site.id",
    "web: Site.folders",
    "web: Site.last",
    "web: Site.sent(page)",
    "store: Store.id",
    "store: Store.values",
    "store: ready(file, repair)",
    "json: to_number(t)",
    "json: Json.value",
    "json: Json.names",
    "json: Json.parts",
    "json: Json.look(path)",
    "json: Json.follow(path)",
    "json: Json.place(name)",
    "net: Client.id",
    "net: Server.id",
    "net: Udp.id",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}
fn read(file: &str) -> String {
    std::fs::read_to_string(root().join(file)).unwrap()
}
/// The texts between quotes, from `start` to `end`.
fn quoted(src: &str, start: &str, end: &str) -> Vec<String> {
    let from = src.find(start).unwrap_or_else(|| panic!("no {start}")) + start.len();
    let part = &src[from..from + src[from..].find(end).unwrap()];
    part.split('"').skip(1).step_by(2).map(|s| s.to_string()).collect()
}
/// The value of a "key" in a line of words.json.
fn value(line: &str, key: &str) -> Option<String> {
    let mut out = String::new();
    let mut letters = line.split_once(&format!("\"{key}\": \""))?.1.chars();
    loop {
        match letters.next()? {
            '"' => return Some(out),
            '\\' => out.push(letters.next()?),
            c => out.push(c),
        }
    }
}
/// What a section of words.json has: `add(x)`, `Client.send(message)`... There is one per line.
fn words(section: &str) -> Vec<String> {
    let all = read("editors/vscode/words.json");
    let Some((_, part)) = all.split_once(&format!("\n  \"{section}\": [\n")) else { return vec![] };
    let of = |l: &str| value(l, "of").map_or(String::new(), |t| t + ".");
    part.lines().take_while(|l| !l.starts_with("  ]")).filter_map(|l| Some(of(l) + &value(l, "use")?)).collect()
}
fn names(section: &str) -> Vec<String> {
    words(section).iter().map(|w| w.split('(').next().unwrap().to_string()).collect()
}

#[test]
fn the_extension_knows_every_word() {
    let check = read("src/check.rs");
    let builtins = quoted(&check, "const BUILTINS: &[&str] = &[", "];");
    let keywords = quoted(&read("src/syntax.rs"), "const KEYWORDS: &[&str] = &[", "];");
    let methods = &check[check.find("fn methods(").unwrap()..];
    let mut bad = vec![];
    let mut compare = |section: &str, wanted: &[String], more: &[&str]| {
        let have = names(section);
        assert!(!wanted.is_empty(), "{section}");
        bad.extend(wanted.iter().filter(|w| !have.contains(w)).map(|w| format!("{section}: {w} is missing in words.json")));
        let extra = have.iter().filter(|h| !wanted.contains(h) && !more.contains(&h.as_str()));
        bad.extend(extra.map(|h| format!("{section}: {h} is in words.json, but doesn't exist")));
    };
    compare("functions", &builtins, &["pi"]);
    compare("language", &keywords, &["parallel", "import", "use"]);
    compare("list", &quoted(methods, "Ty::List(_) => &[", "]"), &[]);
    compare("text", &quoted(methods, "Ty::Text => &[", "]"), &[]);
    compare("map", &quoted(methods, "Ty::Map(..) => &[", "]"), &[]);

    let colors = read("editors/vscode/syntaxes/colibri.json").replace("\\\\b", " ");
    for w in builtins.iter().chain(&keywords) {
        if !colors.split(|c: char| !c.is_alphanumeric() && c != '_').any(|x| x == w) {
            bad.push(format!("{w} has no color in syntaxes/colibri.json"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_extension_knows_the_modules() {
    let mut bad = vec![];
    for f in std::fs::read_dir(root().join("included")).unwrap().map(|f| f.unwrap().path()) {
        if f.extension().is_none_or(|e| e != "coli") {
            continue;
        }
        let module = f.file_stem().unwrap().to_str().unwrap();
        let mut real = vec![];
        let mut thing = String::new();
        for l in std::fs::read_to_string(&f).unwrap().lines() {
            let inside = l.starts_with("    ");
            if !inside && !l.trim().is_empty() && !l.starts_with('#') {
                thing = l.strip_prefix("thing ").map_or(String::new(), |t| format!("{}.", t.trim()));
            }
            let own = l.strip_prefix(if thing.is_empty() { "" } else { "    " }).unwrap_or("");
            if let Some(head) = own.strip_prefix("func ") {
                real.push(format!("{thing}{}", head.trim_end()));
            } else if let (false, false, Some((name, _))) = (thing.is_empty(), own.starts_with([' ', '#']), own.split_once(" = ")) {
                real.push(format!("{thing}{name}"));
            }
        }
        let have = words(module);
        let hidden = |w: &String| HIDDEN.contains(&format!("{module}: {w}").as_str());
        bad.extend(real.iter().filter(|w| !have.contains(w) && !hidden(w)).map(|w| format!("{module}: {w} is missing in words.json")));
        bad.extend(have.iter().filter(|w| !real.contains(w)).map(|w| format!("{module}: {w} is in words.json, but not in included/{module}.coli")));
    }
    assert!(bad.is_empty(), "{}\n(or put it in HIDDEN, in tests/editor.rs)", bad.join("\n"));
}

#[test]
fn check_for_editors() {
    let dir = std::env::temp_dir().join(format!("colibri-editor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (main, tools) = (dir.join("main.coli"), dir.join("tools.coli"));
    std::fs::write(&main, "import tools\ntools.f(2)\nfunc alone(x)\n    print(x)\n").unwrap();
    std::fs::write(&tools, "func f(a)\n    print(a + 1)\n").unwrap();
    let check = |changed: Option<(&Path, &str)>| {
        let mut c = Command::new(COLI);
        c.args(["check", "--json"]).arg(&main);
        if let Some((file, _)) = changed {
            c.arg("--text").arg(file);
        }
        let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let _ = p.stdin.take().unwrap().write_all(changed.map_or("", |c| c.1).as_bytes());
        let o = p.wait_with_output().unwrap();
        assert!(o.stderr.is_empty());
        (String::from_utf8(o.stdout).unwrap(), o.status.code())
    };
    assert_eq!(check(None), ("{\"mistakes\": [], \"unchecked\": [\"alone\"]}\n".into(), Some(0)));
    let (out, code) = check(Some((&main, "\nx = \"é\" + nope\n")));
    assert!(out.contains("\"line\": 2, \"column\": 11, \"message\": ") && out.contains("main.coli\""), "{out}");
    assert_eq!(code, Some(1));
    let (out, _) = check(Some((&tools, "func f(a)\n    print(\"\\q\")\n")));
    assert!(out.contains("tools.coli\", \"line\": 2") && out.contains("`\\\\q` means nothing"), "{out}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A node, or the one inside VS Code. COLIBRI_NODE chooses another one.
fn node() -> Option<PathBuf> {
    let code = ["/Applications/Visual Studio Code.app/Contents/MacOS/Code", "/usr/share/code/code"].map(PathBuf::from);
    let chosen = std::env::var_os("COLIBRI_NODE").map(PathBuf::from);
    let mut all = chosen.into_iter().chain([PathBuf::from("node")]).chain(code);
    all.find(|n| works(Command::new(n).env("ELECTRON_RUN_AS_NODE", "1").arg("--version")))
}
fn works(c: &mut Command) -> bool {
    c.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[test]
fn the_extension_works() {
    let Some(node) = node() else {
        println!("skipped: there is no node here");
        return;
    };
    let test = root().join("editors/vscode/test/test.js");
    let o = Command::new(node).env("ELECTRON_RUN_AS_NODE", "1").env("COLI", COLI).arg(test).output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

#[test]
fn the_extension_can_be_packed() {
    let Some(python) = ["python3", "python"].into_iter().find(|p| works(Command::new(p).arg("--version"))) else {
        println!("skipped: there is no Python here");
        return;
    };
    let file = std::env::temp_dir().join(format!("colibri-{}.vsix", std::process::id()));
    let o = Command::new(python).arg(root().join("editors/vscode/pack.py")).arg(&file).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(std::fs::read(&file).unwrap().starts_with(b"PK"));
    std::fs::remove_file(&file).unwrap();
}
