//! `coli add` and `coli remove`. A package is a folder on GitHub with a Colibri file of the same
//! name. It goes in `packages/name/`, and `packages.txt` remembers where it came from, with the
//! exact version, so that everybody gets the same one.
//! Only Colibri files are kept: nothing of a package is ever started by adding it.

use crate::stop;
use std::path::{Path, PathBuf};
use std::process::Command;

const LIST: &str = "packages.txt";
const TOP: &str = "# The packages of this program. To get them all: coli add\n";
/// `coli add table` is short for `coli add sh4rk0000/colibri/packages/table`.
const OFFICIAL: &str = "sh4rk0000/colibri/packages";

type Res<T> = Result<T, String>;

#[derive(Clone, PartialEq)]
struct Source {
    user: String,
    repo: String,
    folder: Vec<String>,
    version: Option<String>,
}
struct Entry {
    from: Source,
    commit: String,
}

impl Source {
    fn read(text: &str) -> Res<Source> {
        let (place, version) = match text.split_once('@') {
            Some((p, v)) => (p, Some(v)),
            None => (text, None),
        };
        let place = place.trim_start_matches("https://").trim_start_matches("github.com/").trim_end_matches('/').trim_end_matches(".git");
        let place = if place.contains('/') { place.to_string() } else { format!("{OFFICIAL}/{place}") };
        // these go in web addresses and in names of folders
        let fine = |s: &str| {
            !s.is_empty() && !s.starts_with(['.', '-']) && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        };
        let parts: Vec<String> = place.split('/').map(|s| s.to_string()).collect();
        if !parts.iter().all(|p| fine(p)) || !version.is_none_or(|v| v.split('/').all(fine)) {
            return Err(format!("I don't understand `{text}`\nHint: coli add user/project  (from github.com/user/project)"));
        }
        let s = Source { user: parts[0].clone(), repo: parts[1].clone(), folder: parts[2..].to_vec(), version: version.map(|v| v.to_string()) };
        let name = s.name();
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!("`{text}` can't be a package: its name must start with a letter"));
        }
        Ok(s)
    }
    fn place(&self) -> String {
        [&[self.user.clone(), self.repo.clone()], self.folder.as_slice()].concat().join("/")
    }
    /// The name to import: `coli-table`, `colibri-table` and `table.coli` are all `table`.
    fn name(&self) -> String {
        let last = self.folder.last().unwrap_or(&self.repo).to_lowercase();
        let short = last.trim_end_matches(".coli").trim_end_matches("-coli").trim_start_matches("coli-").trim_start_matches("colibri-");
        short.replace(['-', '.'], "_")
    }
    fn text(&self) -> String {
        let version = self.version.as_ref().map_or(String::new(), |v| format!("@{v}"));
        self.place() + &version
    }
}

fn read_list(text: &str) -> Res<Vec<Entry>> {
    let mut out = vec![];
    for l in text.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut words = l.split_whitespace();
        let from = Source::read(words.next().unwrap())?;
        let commit = words.next().unwrap_or("").to_string();
        if !commit.is_empty() && !is_commit(&commit) {
            return Err(format!("I don't understand this line of {LIST}: {l}"));
        }
        out.push(Entry { from, commit });
    }
    Ok(out)
}
fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}
fn load() -> Res<Vec<Entry>> {
    match std::fs::read_to_string(LIST) {
        Ok(t) => read_list(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!("can't read {LIST} ({e})")),
    }
}
fn save(list: &[Entry]) -> Res<()> {
    let lines: String = list.iter().map(|e| format!("{} {}\n", e.from.text(), e.commit)).collect();
    std::fs::write(LIST, format!("{TOP}{lines}")).map_err(|e| format!("can't write {LIST} ({e})"))
}

/// curl and tar come with Windows, Mac and nearly every Linux.
fn tool(name: &str) -> Command {
    if let Some(root) = std::env::var_os("SystemRoot").filter(|_| cfg!(windows)) {
        let p = Path::new(&root).join("System32").join(format!("{name}.exe"));
        if p.is_file() {
            return Command::new(p);
        }
    }
    Command::new(name)
}
fn run(mut c: Command, name: &str) -> Res<Result<Vec<u8>, (i32, String)>> {
    match c.output() {
        Ok(o) if o.status.success() => Ok(Ok(o.stdout)),
        Ok(o) => Ok(Err((o.status.code().unwrap_or(0), String::from_utf8_lossy(&o.stderr).trim().to_string()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!("I need the program `{name}` to get packages, please install it")),
        Err(e) => Err(format!("can't start {name} ({e})")),
    }
}
fn get(what: &str, url: &str, to: Option<&Path>) -> Res<Vec<u8>> {
    let mut c = tool("curl");
    c.args(["-q", "-sSfL", "--retry", "2", "--connect-timeout", "20", "--max-time", "300", "--max-filesize", "100000000"]);
    if std::env::var_os("COLIBRI_GITHUB").is_none() {
        c.args(["--proto", "=https"]);
    }
    if let Some(p) = to {
        c.arg("-o").arg(p);
    }
    c.arg(url);
    run(c, "curl")?.map_err(|(code, msg)| match code {
        22 | 56 if msg.contains("401") || msg.contains("403") || msg.contains("404") => format!("{what} doesn't exist on GitHub, or it is private"),
        5..=7 | 28 | 35 => "can't reach GitHub: is this computer online?".to_string(),
        _ => format!("can't get {what} ({msg})"),
    })
}

/// The commit of a version: a tag, a branch, or the newest one.
fn find_commit(s: &Source) -> Res<String> {
    if let Some(v) = s.version.as_ref().filter(|v| is_commit(v)) {
        return Ok(v.clone());
    }
    let what = format!("{}/{}", s.user, s.repo);
    // the same question as `git clone` asks first, each line is "length commit name"
    let base = std::env::var("COLIBRI_GITHUB").unwrap_or("https://github.com".into());
    let raw = get(&what, &format!("{base}/{what}.git/info/refs?service=git-upload-pack"), None)?;
    let text = String::from_utf8_lossy(&raw);
    let find = |name: &str| {
        text.lines().find_map(|l| {
            let (id, rest) = l.split('\0').next()?.rsplit_once(' ')?;
            let id = id.get(id.len().checked_sub(40)?..)?;
            (rest.trim() == name && is_commit(id)).then(|| id.to_string())
        })
    };
    match &s.version {
        None => find("HEAD").ok_or(format!("{what} is empty")),
        Some(v) => find(&format!("refs/tags/{v}^{{}}"))
            .or_else(|| find(&format!("refs/tags/{v}")))
            .or_else(|| find(&format!("refs/heads/{v}")))
            .ok_or(format!("{what} has no version `{v}`")),
    }
}

/// Copies the Colibri files, and the texts that explain them. Links are not followed.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let (kind, name) = (f.file_type()?, f.file_name().to_string_lossy().to_string());
        if kind.is_dir() && name != "packages" && !name.starts_with('.') {
            copy(&f.path(), &to.join(&name))?;
        } else if kind.is_file() && (name.ends_with(".coli") || name == LIST || name.starts_with("README") || name.starts_with("LICENSE")) {
            std::fs::copy(f.path(), to.join(&name))?;
        }
    }
    Ok(())
}

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        let _ = std::fs::remove_dir("packages"); // only if it is empty
    }
}

fn install(e: &Entry) -> Res<()> {
    let (s, name) = (&e.from, e.from.name());
    let disk = |x: std::io::Error| format!("can't write the package `{name}` ({x})");
    let temp = Temp(Path::new("packages").join(format!(".new-{}", std::process::id())));
    std::fs::create_dir_all(temp.0.join("all")).map_err(disk)?;
    let base = std::env::var("COLIBRI_GITHUB").unwrap_or("https://codeload.github.com".into());
    get(&s.text(), &format!("{base}/{}/{}/tar.gz/{}", s.user, s.repo, e.commit), Some(&temp.0.join("all.tar.gz")))?;
    let mut c = tool("tar");
    c.current_dir(&temp.0).args(["-xzf", "all.tar.gz", "-C", "all"]);
    // a link that can't be made, for example, is no problem: what we need is checked below
    let problem = run(c, "tar")?.err().map(|x| x.1);
    let top = std::fs::read_dir(temp.0.join("all")).map_err(disk)?.flatten().find(|f| f.path().is_dir());
    let Some(top) = top else { return Err(format!("can't open the package `{name}` ({})", problem.unwrap_or_default())) };
    let folder = s.folder.iter().fold(top.path(), |p, f| p.join(f));
    let real = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_file());
    let inside = matches!((folder.canonicalize(), top.path().canonicalize()), (Ok(f), Ok(t)) if f.starts_with(&t));
    if !inside || !real(&folder.join(format!("{name}.coli"))) {
        let hint = format!("Hint: a package needs a file {name}.coli");
        return Err(match s.place().strip_prefix(OFFICIAL) {
            Some(_) => format!("there is no official package `{name}`\nHint: for one made by somebody else, write coli add user/project"),
            None => format!("{} is not a Colibri package\n{hint}", s.place()),
        });
    }
    copy(&folder, &temp.0.join("new")).map_err(disk)?;
    let to = Path::new("packages").join(&name);
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(disk)?;
    }
    std::fs::rename(temp.0.join("new"), &to).map_err(disk)
}

fn add_one(list: &mut Vec<Entry>, e: Entry, renew: bool) -> Res<()> {
    let name = e.from.name();
    let to = Path::new("packages").join(&name);
    let old = list.iter().position(|o| o.from.name() == name);
    if let Some(o) = old.filter(|&i| list[i].from.place() != e.from.place()) {
        return Err(format!("there is already a package `{name}`, from {}\nHint: coli remove {name}", list[o].from.place()));
    }
    if old.is_none() && to.exists() {
        return Err(format!("packages/{name} already exists, and it doesn't come from `coli add`"));
    }
    if let Some(i) = old.filter(|_| to.exists()) {
        if !renew {
            return Ok(()); // another package needs it too: the version that is here stays
        }
        if list[i].commit == e.commit && list[i].from == e.from {
            println!("{name} is already the newest");
            return Ok(());
        }
    }
    install(&e)?;
    println!("added {name}   (write `import {name}` in your program)");
    let needs = std::fs::read_to_string(to.join(LIST)).map(|t| read_list(&t)).unwrap_or(Ok(vec![]))?;
    match old {
        Some(i) => list[i] = e,
        None => list.push(e),
    }
    save(list)?;
    needs.into_iter().try_for_each(|n| add_one(list, complete(n)?, false))
}
fn complete(mut e: Entry) -> Res<Entry> {
    if e.commit.is_empty() {
        e.commit = find_commit(&e.from)?;
    }
    Ok(e)
}

fn add_all(names: &[String]) -> Res<()> {
    let mut list = load()?;
    if !names.is_empty() {
        for n in names {
            let from = Source::read(n)?;
            add_one(&mut list, complete(Entry { from, commit: String::new() })?, true)?;
        }
        return Ok(());
    }
    if list.is_empty() {
        return Err("which package?\nHint: coli add table".into());
    }
    let missing: Vec<String> = list.iter().map(|e| e.from.name()).filter(|n| !Path::new("packages").join(n).exists()).collect();
    for n in &missing {
        let i = list.iter().position(|e| e.from.name() == *n).unwrap();
        list[i] = complete(Entry { from: list[i].from.clone(), commit: list[i].commit.clone() })?;
        install(&list[i])?;
        println!("added {n}");
    }
    if missing.is_empty() {
        println!("all the packages are already there");
    }
    save(&list)
}

fn remove_all(names: &[String]) -> Res<()> {
    let mut list = load()?;
    if names.is_empty() {
        return Err("which package?".into());
    }
    for n in names {
        let Some(i) = list.iter().position(|e| e.from.name() == *n || e.from.text() == *n) else {
            return Err(format!("the package `{n}` is not in {LIST}"));
        };
        let name = list.remove(i).from.name();
        let dir = Path::new("packages").join(&name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("can't delete packages/{name} ({e})"))?;
        }
        save(&list)?;
        println!("removed {name}");
    }
    let _ = std::fs::remove_dir("packages"); // only if it is empty
    if list.is_empty() {
        let _ = std::fs::remove_file(LIST);
    }
    Ok(())
}

pub fn add(names: &[String]) {
    add_all(names).unwrap_or_else(|e| stop(&format!("Error: {e}")))
}
pub fn remove(names: &[String]) {
    remove_all(names).unwrap_or_else(|e| stop(&format!("Error: {e}")))
}
