//! `coli build --web`: one page with everything inside. Any site can hold it, and a double click opens it too.

use crate::check::Checker;
use crate::gen::{walk, walk_expr, Node};
use crate::stop;
use crate::syntax::{Expr, Kind};
use std::path::{Path, PathBuf};

const PAGE: &str = include_str!("../runtime/page.html");
const SCRIPTS: [&str; 3] = [include_str!("../runtime/web.js"), include_str!("../runtime/window.js"), include_str!("../runtime/page.js")];
const CARD: &str = include_str!("../runtime/card.js"); // only for a program with `game`

fn base64(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() / 3 * 4 + 4);
    for p in b.chunks(3) {
        let v = (p[0] as u32) << 16 | (*p.get(1).unwrap_or(&0) as u32) << 8 | *p.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= p.len() { SIGNS[(v >> (18 - 6 * k)) as usize & 63] as char } else { '=' });
        }
    }
    s
}
fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// The files that the program needs: those that it names in a text, and those of the option --with.
pub struct Files {
    pub inside: Vec<(String, PathBuf)>,
    /// What the program writes itself is left out: it belongs to the one who made it.
    pub left_out: Vec<String>,
    /// Links: what is behind is perhaps private, and the page is for everybody.
    pub links: Vec<String>,
}
pub fn files(c: &Checker, main: &Path, with: &[String]) -> Files {
    let dir = main.parent().unwrap_or(Path::new(""));
    let mut names: Vec<String> = vec![];
    let mut written = vec![];
    let mut look = |n: Node| {
        let Node::Expr(e) = n else { return };
        if let Kind::Call(f, a) = &e.kind {
            if let ("write_file" | "append_file" | "delete_file", Some(Expr { kind: Kind::Text(t), .. })) = (f.as_str(), a.list.first()) {
                written.push(t.clone());
            }
        }
        if let Kind::Text(t) = &e.kind {
            if !names.contains(t) {
                names.push(t.clone());
            }
        }
    };
    let program = c.program();
    walk(&program.main, &mut look);
    program.funcs.iter().for_each(|f| walk(&f.body, &mut look));
    for t in &program.things {
        t.fields.iter().for_each(|x| walk_expr(&x.2, &mut look));
        t.methods.iter().for_each(|f| walk(&f.body, &mut look));
    }
    let mut all = Files { inside: vec![], left_out: vec![], links: vec![] };
    let here = Path::new(".").join(dir).canonicalize();
    for name in names {
        let plain = !name.contains(['\\', ':', '\0', '\n']) && name.split('/').all(|p| p == "." || !p.starts_with('.')) && !name.starts_with('/');
        let path = dir.join(&name);
        if !plain || name.is_empty() {
            continue;
        }
        let outside = || !matches!((&here, path.canonicalize()), (Ok(h), Ok(p)) if p.starts_with(h));
        if (path.is_file() || name.ends_with('/') && path.is_dir()) && outside() {
            all.links.push(name);
        } else if path.is_file() {
            let made = std::fs::read(&path).is_ok_and(|b| b.starts_with(b"colibri store "));
            if made || written.contains(&name) {
                all.left_out.push(name);
            } else {
                put(&mut all, &name, path);
            }
        } else if name.ends_with('/') && path.is_dir() {
            put(&mut all, &name, path);
        }
    }
    for name in with {
        let path = dir.join(name);
        if Path::new(name).is_absolute() || name.split(['/', '\\']).any(|p| p == "..") {
            stop(&format!("Error: \"{name}\" can't go in the page: only what is in the folder of the program"));
        }
        if !path.exists() {
            stop(&format!("Error: there is no \"{name}\" next to {}", main.display()));
        }
        put(&mut all, &name.replace('\\', "/"), path);
    }
    all.inside.sort();
    all.inside.dedup();
    all.left_out.retain(|n| !all.inside.iter().any(|i| i.0 == *n));
    all.links.retain(|n| !all.inside.iter().any(|i| i.0 == *n));
    all.links.sort();
    all.links.dedup();
    all
}
fn put(all: &mut Files, name: &str, path: PathBuf) {
    let name = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect::<Vec<_>>().join("/");
    if !path.is_dir() {
        return all.inside.push((name, path));
    }
    for f in std::fs::read_dir(&path).into_iter().flatten().flatten() {
        let inside = f.file_name().to_string_lossy().into_owned();
        if inside.starts_with('.') {
            continue;
        }
        let inside = format!("{name}/{inside}");
        if f.path().is_symlink() {
            all.links.push(inside);
        } else {
            put(all, &inside, f.path());
        }
    }
}

/// Puts the compiled program and its files in the page.
pub fn make(title: &str, code: &[u8], files: &Files) -> String {
    let mut data = format!("<script type=\"text/plain\" id=\"program\">{}</script>", base64(code));
    for (name, path) in &files.inside {
        let b = std::fs::read(path).unwrap_or_else(|e| stop(&format!("Error: can't read {} ({e})", path.display())));
        data += &format!("\n<script type=\"text/plain\" data-file=\"{}\">{}</script>", safe(name), base64(&b));
    }
    let card = if code.windows(10).any(|w| w == b"card_start") { CARD } else { "" };
    PAGE.replacen("TITLE", &safe(title), 1).replacen("{};\nSCRIPTS", &(crate::language::for_pages() + ";\n" + card + &SCRIPTS.concat()), 1).replacen("FILES\n", &(data + "\n"), 1)
}
