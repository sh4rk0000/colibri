//! The translations of languages/: every message of the sources is there in French, nothing is
//! there for nothing, and the mistakes of errors.txt are all told in French (errors.fr.txt).

mod limit;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "../src/language.rs"]
#[allow(dead_code)]
mod language;
use language::{parts, read, Part, ALL};
#[path = "../src/official.rs"]
mod official;

/// Where a message has something else each time.
const HOLE: char = '\u{1}';

/// Texts with a space that nobody has to translate: code, and what programs say to each other.
/// \u{1} is a hole.
const NOT_MESSAGES: &[&str] = &[
    // code that a hint shows
    "a if test else b", "catch error", "for i in 1 to 10", "[x * 2 for x in list]", "\u{1} = 0", "import \u{1}", "func \u{1}()",
    "results = parallel [work(x) for x in list]", "coli \u{1} \u{1}", "coli new hello", "coli add table", "coli remove \u{1}", "coli remove table",
    "coli run \u{1}", "cd \u{1}", "coli tidy --check app.coli", "coli build app.coli --windows --linux --mac --web -o name",
    "coli version    coli update    coli uninstall", "for color_name in [\"red\", \"yellow\", \"green\"]", "print(color(\"Colibri\", color_name))",
    "irm \u{1}/install.ps1 | iex", "curl -fsSL \u{1}/install.sh | sh", "& ([scriptblock]::Create((irm \u{1}/install.ps1))) uninstall", "colibri \u{1}",
    // for people who work on Colibri
    "nobody else has it yet", "a value", "builtin \u{1}", "func ", ", coli add ",
    // names inside the compiler
    "thing \u{1}.\u{1}", "init \u{1}", "after \u{1}", "after =",
    // in packages.txt, that is given to others
    "# The packages of this program. To get them all: coli add",
    // the value of a number
    "not a number",
    // the answers of a tool, of a file, of a site
    "#define HTTPS 1", "curl -q -K -", "colibri store 1", "colibri store ",
    "<script type=\"text/plain\" id=\"program\">\u{1}</script>", "<script type=\"text/plain\" data-file=\"\u{1}\">\u{1}</script>", "fmt ", "ctrl ", "shift ",
    // the C code and the keys of `coli speed`, `coli step` and `coli watch`
    "#define SPEED 1", "#define static static __attribute__((nodebug))", "// `coli speed` puts runtime/speed.c here", "\u{1}\u{1}#undef static",
    "%Y-%m-%d %H:%M:%S", "\u{1} ms", "u\u{1} u\u{1}",
    "(thread \u{1}: looked at \u{1} times, waiting \u{1}, not readable \u{1}, \u{1} ms of work)", "(all: \u{1} ms, \u{1} ms outside of the lines, \u{1} ms for the system)", "// \u{1}", "x1b[36m-- \u{1}x1b[0m",
    // what `coli blocks` says to the browser, before the page itself
    "HTTP/1.1 200 r", "HTTP/1.1 \u{1} r", "Content-Type: \u{1}r", "Content-Type: application/x-ndjsonr", "Content-Length: \u{1}r",
    "Cache-Control: no-storer", "Referrer-Policy: no-referrerr", "X-Content-Type-Options: nosniffr", "Connection: closer",
    "Content-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'r",
    "text/html; charset=utf-8", "text/css; charset=utf-8", "text/javascript; charset=utf-8", "text/plain; charset=utf-8",
    "Blockibri: \u{1}", "coli blocks app.coli",
    "data-place=\"computer\" data-language=\"\u{1}\"", "open location \"\u{1}\"",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}
fn text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap().replace("\r\n", "\n")
}
fn files(dir: &str, end: &str) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(root().join(dir)).unwrap().map(|f| f.unwrap().path()).collect();
    v.retain(|f| f.to_str().unwrap().ends_with(end));
    v.sort();
    v
}

/// The texts between " " of a file in Rust, C, JavaScript or Colibri, without the comments.
fn texts(t: &str, comment: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let starts = |i: usize, s: &str| s.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        if starts(i, comment) {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if comment == "//" && c[i] == '\'' && (c.get(i + 2) == Some(&'\'') || c.get(i + 1) == Some(&'\\')) {
            i += if c[i + 1] == '\\' { 3 } else { 2 }; // the letter '"' is not the start of a text
            while c[i - 1] != '\'' && c[i] != '\'' {
                i += 1;
            }
            i += usize::from(c[i] == '\'');
        } else if c[i] == '"' {
            let mut s = String::new();
            i += 1;
            while i < c.len() && c[i] != '"' {
                if c[i] == '\\' {
                    i += 1;
                    match c[i] {
                        'n' => s.push('\n'),
                        '\n' => {
                            while c[i + 1].is_whitespace() {
                                i += 1;
                            }
                        }
                        '{' | '}' if comment == "#" => s.extend(['\\', c[i]]),
                        x => s.push(x),
                    }
                } else {
                    s.push(c[i]);
                }
                i += 1;
            }
            i += 1;
            out.push(s);
        } else {
            i += 1;
        }
    }
    out
}

/// The text between " " right after each `before`: t("...")
fn after(all: &str, before: &str) -> Vec<String> {
    let whole_word = |i: usize| !all[..i].ends_with(|x: char| x.is_alphanumeric());
    let places = all.match_indices(before).filter(|(i, _)| whole_word(*i)).map(|(i, _)| all[i + before.len()..].lines().next().unwrap());
    places.filter(|l| l.starts_with('"')).map(|l| texts(l, "//").remove(0)).collect()
}

/// What changes becomes a HOLE: {name}, {}, {0}, and %s or %.*s in C.
fn holes(t: &str, c: bool) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(x) = rest.chars().next() {
        let hole = match x {
            '%' if c => rest[1..].find(|x: char| x.is_ascii_alphabetic() || x == '%').map(|n| n + 2 + rest[n + 1..].starts_with("ll") as usize * 2),
            '{' if !c => rest.find('}').map(|n| n + 1).filter(|n| {
                let name = rest[1..n - 1].split(':').next().unwrap();
                name.chars().all(|x| x.is_alphanumeric() || x == '_' || x == '.') && !name.ends_with('.')
            }),
            _ => None,
        };
        let twice = !c && (rest.starts_with("{{") || rest.starts_with("}}")); // a real brace
        out.push(if hole.is_some() && !twice { HOLE } else { x });
        let n = if twice { 2 } else { hole.unwrap_or(x.len_utf8()) };
        rest = &rest[n..];
    }
    out
}

/// What has data-t in a page: its text, or the attributes that it names.
fn tagged(html: &str) -> Vec<String> {
    let tags = html.split('<').filter_map(|t| t.split_once('>')).filter(|t| t.0.contains("data-t="));
    tags.flat_map(|(tag, inside)| {
        let value = |name: &str| tag.split_once(&format!(" {name}=\"")).map_or("", |x| x.1.split('"').next().unwrap());
        value("data-t").split(' ').map(|n| if n == "text" { inside } else { value(n) }.to_string()).collect::<Vec<_>>()
    })
    .collect()
}

/// Every text of the sources that can be a message or a piece of one, one line each.
/// True: it has several words, so it must be translated.
fn sources() -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut add = |all: Vec<String>, c: bool, must: &dyn Fn(&str) -> bool| {
        for t in all.iter().flat_map(|t| t.lines()) {
            let t = holes(t.trim_start(), c);
            let t = t.strip_prefix("Error: ").or(t.strip_prefix("Hint: ")).unwrap_or(&t);
            let words = t.contains(' ') && t.contains(char::is_alphabetic);
            out.push((t.to_string(), words && must(t) && !NOT_MESSAGES.contains(&t.trim_end()) && !NOT_MESSAGES.contains(&t)));
        }
    };
    for f in files("src", ".rs").into_iter().chain([root().join("playground/src/run.rs")]) {
        let inside = ["gen.rs", "language.rs", "web.rs", "tree.rs"].iter().any(|n| f.ends_with(n)); // they say nothing
        // JSON, and colors around what `say` already translates
        let said = |t: &str| !t.contains("\": ") && !t.contains(" | ") && !t.contains(&format!("{HOLE}Error"));
        if !inside {
            add(texts(&text(&f), "//"), false, &|t| said(t) || t.contains('`'));
        }
    }
    for f in files("included", ".c").into_iter().chain([root().join("runtime/colibri.c")]) {
        // a message starts with a small letter, or with what it is about
        let said = |t: &str| {
            let start = t.starts_with(|x: char| x.is_ascii_lowercase() || matches!(x, '"' | '`' | '\\' | HOLE));
            let words = t.split(' ').filter(|w| w.len() > 1 && w.chars().all(|x| x.is_ascii_lowercase() || x == '\'')).count();
            start && words > 0 && !t.contains(" = ") && !t.contains("charset=")
        };
        add(texts(&text(&f), "//"), true, &said);
    }
    for f in files("included", ".coli") {
        let all: String = text(&f).lines().filter(|l| l.trim_start().starts_with("fail(")).map(|l| l.to_string() + "\n").collect();
        add(texts(&all, "#"), false, &|_| true);
    }
    // VS Code: t("...") in the extension, and what package.json shows
    let extension = root().join("editors/vscode");
    add(after(&text(&extension.join("extension.js")), "t("), false, &|_| true);
    let package = text(&extension.join("package.json"));
    for name in ["\"description\": ", "\"title\": "] {
        add(after(&package, name), false, &|t| t != "Colibri");
    }
    // the page: t("..."), what has data-t, the titles and the lines of the examples
    let page = text(&root().join("playground/site/index.html"));
    add(after(&page, "t("), false, &|_| true);
    let (html, script) = page.split_once("<script>").unwrap();
    add(tagged(html), false, &|_| true);
    add(tagged(&text(&root().join("playground/site/games.html"))), false, &|_| true);
    let examples = script.split_once("};").unwrap().0;
    add(examples.lines().filter_map(|l| l.strip_prefix("  \"")?.split_once("\": `")).map(|x| x.0.to_string()).collect(), false, &|_| true);
    add(examples.lines().map(|l| l.replace('{', "{{").replace('}', "}}")).collect(), false, &|_| false);
    // the pages of `coli build --web`
    add(["page.js", "web.js", "window.js"].iter().flat_map(|f| after(&text(&root().join("runtime").join(f)), "say(")).collect(), false, &|_| true);
    // the page of the packages, and what each official one is for
    let packages = root().join("playground/site/packages");
    add(after(&text(&packages.join("packages.js")), "t("), false, &|_| true);
    add(tagged(&text(&packages.join("index.html"))), false, &|_| true);
    for (_, t) in official::ALL {
        add(vec![official::about(t).to_string()], false, &|_| true);
    }
    // the worker sends these to the page
    add(texts(&text(&root().join("playground/site/worker.js")), "//"), false, &|t| t.len() > 30 && !t.contains(';'));
    out
}

/// What is in the holes of a message when it is this text. See `fit` in src/language.rs.
fn fit<'a>(key: &[Part], text: &'a str) -> Option<Vec<&'a str>> {
    let (mut rest, mut out, mut hole) = (text, vec![], false);
    for (i, p) in key.iter().enumerate() {
        let Part::Text(x) = p else {
            hole = true;
            continue;
        };
        let at = if i + 1 == key.len() && hole { rest.ends_with(x).then(|| rest.len() - x.len())? } else { rest.find(x)? };
        if hole {
            out.push(&rest[..at]);
        } else if at > 0 {
            return None;
        }
        hole = false;
        rest = &rest[at + x.len()..];
    }
    if hole {
        out.push(rest);
    }
    (hole || rest.is_empty()).then_some(out)
}
fn plain(key: &[Part]) -> String {
    key.iter().map(|p| if let Part::Text(t) = p { t.to_string() } else { HOLE.to_string() }).collect()
}

/// Is this text of the sources in the file? What goes in a hole that is not translated must be
/// something of the user (a hole there too) or code, not English words.
fn is_there(source: &str, all: &[(&str, bool, &str, &str)]) -> bool {
    let list = |name: &str, t: &str| all.iter().any(|e| e.1 && e.0 == name && fit(&parts(e.2), t).is_some());
    // `written by x{}`: what comes at the end is often nothing
    let short = source.strip_suffix(HOLE).filter(|s| s.ends_with(char::is_alphabetic)).unwrap_or(source);
    all.iter().any(|e| {
        let text = e.2.replace("{}", "\u{1}");
        let key = parts(&text);
        let Some(inside) = fit(&key, source).or_else(|| fit(&key, short)) else { return false };
        let names = key.iter().enumerate().filter_map(|(i, p)| if let Part::Hole(_, l) = p { Some((i, *l)) } else { None });
        names.zip(inside).all(|((i, name), t)| {
            let around = |k: usize, end: bool| matches!(key.get(k), Some(Part::Text(x)) if if end { x.ends_with(['`', '"']) } else { x.starts_with(['`', '"']) });
            let quoted = i > 0 && around(i - 1, true) && around(i + 1, false) || t.starts_with('`') && t.ends_with('`');
            let code = t.ends_with(')') && t.find('(').is_some_and(|p| !t[..p].contains(' '));
            let braces = t.starts_with('{') && t.ends_with('}');
            list(name, t) || quoted || code || braces || !t.contains(char::is_alphabetic)
        })
    })
}

#[test]
fn every_message_is_translated() {
    let _limit = limit::start();
    let sources = sources();
    assert!(sources.iter().filter(|s| s.1).count() > 400);
    let mut bad = vec![];
    for (name, file) in ALL {
        let file = file.replace("\r\n", "\n");
        let all: Vec<_> = read(&file).collect();
        for (title, _, key, says) in &all {
            let (k, s) = (parts(key), parts(says));
            let names = |p: &[Part]| {
                let mut v: Vec<String> = p.iter().filter_map(|p| if let Part::Hole(n, _) = p { Some(n.to_string()) } else { None }).collect();
                v.sort();
                v.dedup();
                v
            };
            if names(&k) != names(&s) && !key.ends_with("(os error {number})") {
                bad.push(format!("languages/{name}.txt: the holes are not the same in\n    {key}\n    {says}"));
            }
            if names(&k).len() > 8 || k.windows(2).any(|w| matches!(w, [Part::Hole(..), Part::Hole(..)])) || k.iter().filter(|p| matches!(p, Part::Hole(..))).count() != names(&k).len() {
                bad.push(format!("languages/{name}.txt: 8 holes at most, all with another name, and something between them:\n    {key}"));
            }
            let key = plain(&k);
            // {reason}: what the system says is not in the sources
            if *title != "reason" && !sources.iter().any(|(t, _)| fit(&source_parts(t), &key).is_some()) {
                bad.push(format!("languages/{name}.txt: nothing in the sources says this any more, remove it or correct it:\n    {}", key.replace(HOLE, "{...}")));
            }
        }
        if *name != "fr" {
            continue; // the others can be partial
        }
        let mut missing: Vec<_> = sources.iter().filter(|s| s.1 && !is_there(&s.0, &all)).map(|s| s.0.replace(HOLE, "{...}")).collect();
        missing.sort();
        missing.dedup();
        for m in missing {
            bad.push(format!("no French for\n    {m}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{}\n\nFor each message, languages/fr.txt needs two lines in the right part of the file: the English with names\nin the holes, like `{{name}}` is {{kind}}, then the French with 4 spaces in front.\nIf it is code and not a sentence, add it to NOT_MESSAGES in tests/languages.rs.\n",
        bad.join("\n")
    );
}
/// A text of the sources, as something to compare with.
fn source_parts(t: &str) -> Vec<Part<'_>> {
    let mut out = vec![];
    for (i, x) in t.split(HOLE).enumerate() {
        if i > 0 && out.last() != Some(&Part::Hole("", "")) {
            out.push(Part::Hole("", ""));
        }
        if !x.is_empty() {
            out.push(Part::Text(x));
        }
    }
    out
}

fn coli(language: &str, dir: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.args(args).env("COLIBRI_LANG", language).env("COLIBRI_NO_WINDOW", "3").current_dir(dir).stdin(Stdio::null());
    c.output().unwrap()
}
fn both(o: &Output) -> String {
    (String::from_utf8_lossy(&o.stdout) + String::from_utf8_lossy(&o.stderr)).replace("\r\n", "\n")
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn temp(name: &str) -> Temp {
    let dir = std::env::temp_dir().join(format!("colibri-language-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Temp(dir)
}

#[test]
fn mistakes_are_explained_in_french() {
    let _limit = limit::start();
    let ok = root().join("tests/ok").to_str().unwrap().replace('\\', "/");
    let dir = temp("errors");
    let mut all = vec![];
    for case in text(&root().join("tests/errors.txt")).split("===\n") {
        let (program, want) = case.split_once("---\n").unwrap();
        std::fs::write(dir.0.join("a.coli"), program.replace("TESTS", &ok)).unwrap();
        let out = both(&coli("fr", &dir.0, &["run", "a.coli"]));
        let line = out.lines().find_map(|l| l.starts_with("Erreur").then(|| l.find("ligne ").map_or(l, |p| &l[p..]))).unwrap_or("?").to_string();
        let hint = out.lines().find(|l| l.starts_with("Conseil")).map_or(String::new(), |l| format!("{l}\n"));
        all.push(format!("{}\n---\n{line}\n{hint}", want.trim_end()));
    }
    let (file, got) = (root().join("tests/errors.fr.txt"), all.join("===\n"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, &got).unwrap();
    }
    let want = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
    let news: Vec<_> = got.split("===\n").filter(|c| !want.contains(c)).collect();
    assert!(
        got == want,
        "tests/errors.fr.txt is not the French of tests/errors.txt any more. Correct languages/fr.txt if a sentence is bad, then\nBLESS=1 cargo test --test languages   and read what changed in the file.\n\n{}",
        news.join("\n")
    );
}

#[test]
fn the_program_and_the_system_choose() {
    let _limit = limit::start();
    let dir = temp("choose");
    let run = |language: &str, program: &str| {
        std::fs::write(dir.0.join("a.coli"), program).unwrap();
        both(&coli(language, &dir.0, &["run", "a.coli"]))
    };
    let zero = "a = 0\nprint(1 / a)";
    for name in ["fr", "FR", "fr_FR.UTF-8", "fr-CA"] {
        assert_eq!(run(name, zero), "Erreur à la ligne 2 : impossible de diviser par zéro\n", "{name}");
    }
    for name in ["en", "en_US.UTF-8", "C", "xx", "french"] {
        assert_eq!(run(name, zero), "Error on line 2: can't divide by zero\n", "{name}");
    }
    let caught = "try\n    print(number(\"x\"))\ncatch e\n    print(\"Oh: {e}\")\n";
    assert_eq!(run("fr", caught), "Oh: \"x\" n'est pas un nombre (vérifie d'abord avec is_number)\n");
    // what a program says itself never changes, even when Colibri could say the same
    let own = "try\n    fail(\"can't divide by zero\")\ncatch e\n    print(e == \"can't divide by zero\")\nfail(\"log needs a number above zero\")";
    assert_eq!(run("fr", own), "true\nErreur à la ligne 5 : log needs a number above zero\n");
    let cores = "func f(i)\n    if i == 2\n        fail(\"can't divide by zero\")\n    return i\nprint(parallel [f(i) for i in 1 to 3])";
    assert_eq!(run("fr", cores), "Erreur à la ligne 3 : can't divide by zero\n");
    assert_eq!(run("fr", "print(parallel [1 / (i - 2) for i in 1 to 3])"), "Erreur à la ligne 1 : impossible de diviser par zéro\n");
    // very long, with accents: never cut in the middle of a letter
    for n in [900, 975, 976, 990, 1001, 1100] {
        assert!(!run("fr", &format!("import ui\nui.look(\"é\" * {n})")).contains('\u{fffd}'), "{n}");
    }
    // a computer in French changes nothing: only COLIBRI_LANG does
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    c.args(["run", "a.coli"]).env_remove("COLIBRI_LANG").envs([("LANG", "fr_FR.UTF-8"), ("LC_ALL", "fr_FR.UTF-8"), ("LC_MESSAGES", "fr_FR.UTF-8")]);
    for (program, says) in [(zero, "Error on line 2: can't divide by zero"), ("prin(1)", "`prin` doesn't exist")] {
        std::fs::write(dir.0.join("a.coli"), program).unwrap();
        assert!(both(&c.current_dir(&dir.0).output().unwrap()).contains(says), "{says}");
    }
    // a language that has only a start: the rest is in English
    assert_eq!(run("es", zero), "Error en la línea 2: no se puede dividir entre cero\n");
    assert!(run("es", "print(log(0))").starts_with("Error en la línea 1: log needs"));
}

#[test]
fn the_command_line_in_french() {
    let _limit = limit::start();
    let dir = temp("command");
    let coli = |args: &[&str]| both(&coli("fr", &dir.0, args));
    assert!(coli(&[]).starts_with("Colibri, le petit langage rapide pour les serveurs, les outils et les applis\n\n  coli new hello            commencer un nouveau programme\n"));
    assert_eq!(coli(&["run", "jeu"]), "Erreur : le fichier jeu n'existe pas\nConseil : va d'abord dans le dossier de ton programme : cd dossier\n");
    assert!(coli(&["new", "jeu"]).ends_with("\nPour le lancer :\n  cd jeu\n  coli run jeu.coli\n"));
    let program = text(&dir.0.join("jeu/jeu.coli"));
    assert!(program.starts_with("# Ton premier programme. Pour le lancer : coli run jeu.coli\nname = ask(\"Comment tu t'appelles ? \")\n"), "{program}");
    assert_eq!(coli(&["tidy", "--check", "jeu"]), "Tout est déjà rangé.\n");
    assert_eq!(coli(&["check", "jeu/jeu.coli"]), "Aucune erreur trouvée.\n");
    std::fs::write(dir.0.join("a.coli"), "# hé\nx = nme\n").unwrap();
    let json = coli(&["check", "--json", "a.coli"]);
    assert!(json.contains("\"message\": \"`nme` n'existe pas\"") && json.contains("n'existe pas\\u000aConseil : écris d'abord"), "{json}");
}
