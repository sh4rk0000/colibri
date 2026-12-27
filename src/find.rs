//! `coli find`, and what GitHub knows about a project. There is no list of ours: a project on
//! GitHub with the topic `colibri-package` is found by itself.
//! Its name, its description and all the rest are written by strangers: `clean` before showing them.

use crate::json::Cut;
use crate::packages::{run, tool, Source};
use crate::{language, official};

pub const TOPIC: &str = "colibri-package";
const PAGE: &str = "https://sh4rk0000.github.io/colibri/packages/";

pub struct Project {
    /// user/project
    pub place: String,
    pub about: String,
    pub stars: u64,
    /// "" when there is none
    pub license: String,
    /// the day of the last change
    pub day: String,
    pub old: bool,
}

/// One line that can't move the cursor, change colors, or turn the letters around.
pub fn clean(t: &str, most: usize) -> String {
    let bad = |c: char| c.is_control() || matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}');
    let t: String = t.chars().map(|c| if bad(c) { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= most { t } else { t.chars().take(most - 3).collect::<String>().trim_end().to_string() + "..." }
}

fn ask_github(path: &str) -> Result<String, String> {
    let ours = std::env::var("COLIBRI_GITHUB").ok(); // for the tests
    let mut c = tool("curl");
    // the address comes from us, and only its own answer is read: no other page is followed
    c.args(["-q", "-sS", "--connect-timeout", "5", "--max-time", "12", "--max-filesize", "5000000", "-w", "\n%{http_code}"]);
    c.arg(format!("{}/{path}", ours.unwrap_or("https://api.github.com".into())));
    let out = run(c, "curl")?.map_err(|(code, msg)| match code {
        5..=7 | 28 | 35 => "can't reach GitHub: is this computer online?".to_string(),
        _ => format!("can't get the list of GitHub ({})", clean(&msg, 200)),
    })?;
    let out = String::from_utf8_lossy(&out);
    match out.rsplit_once('\n') {
        Some((text, "200")) => Ok(text.to_string()),
        Some((_, "403" | "429")) => Err("GitHub only answers a few questions per minute: wait a minute, then try again".into()),
        Some((_, code)) => Err(format!("can't get the list of GitHub ({code})")),
        None => Err("can't get the list of GitHub (no answer)".into()),
    }
}

/// The projects of an answer. They are objects `depth` levels inside.
fn read(text: &str, depth: usize) -> Option<Vec<Project>> {
    let mut cut = Cut::new(text);
    cut.all().ok()?;
    let mut out: Vec<Project> = vec![];
    let mut path: Vec<&str> = vec![];
    let mut key = "";
    for piece in &cut.out {
        let (kind, value) = piece.split_at(1);
        match kind {
            "k" => key = value,
            "{" | "[" => {
                path.push(key);
                key = "";
                if path.len() == depth {
                    out.push(Project { place: String::new(), about: String::new(), stars: 0, license: String::new(), day: String::new(), old: false });
                }
            }
            "]" => {
                path.pop();
            }
            _ => {
                let Some(p) = out.last_mut() else { continue };
                let inside = path.get(depth).copied().filter(|_| path.len() == depth + 1);
                match (inside, key, kind) {
                    (None, _, _) if path.len() != depth => {}
                    (None, "full_name", "s") => p.place = value.into(),
                    (None, "description", "s") => p.about = clean(value, 100),
                    (None, "stargazers_count", "n") => p.stars = value.parse().unwrap_or(0),
                    (None, "pushed_at", "s") => p.day = value.get(..10).filter(|d| d.chars().all(|c| c.is_ascii_digit() || c == '-')).unwrap_or("").into(),
                    (None, "archived", "b") => p.old = value == "true",
                    (Some("license"), "spdx_id", "s") => p.license = clean(value, 30),
                    _ => {}
                }
            }
        }
    }
    // only those that `coli add` understands
    out.retain(|p| p.place.matches('/').count() == 1 && Source::read(&p.place).is_ok_and(|s| crate::included::find(s.name().as_ref()).is_none()));
    Some(out)
}

/// What GitHub knows about this project, if it answers.
pub fn project(place: &str) -> Option<Project> {
    read(&ask_github(&format!("repos/{place}")).ok()?, 1)?.pop()
}

/// The packages of everybody with these words, the most liked first.
pub fn search(words: &[String]) -> Result<Vec<Project>, String> {
    let words: String = words.iter().map(|w| encode(w) + "+").collect();
    let text = ask_github(&format!("search/repositories?q={words}topic:{TOPIC}+archived:false&sort=stars&per_page=30"))?;
    let mut all = read(&text, 3).ok_or("can't get the list of GitHub (I don't understand its answer)")?;
    all.retain(|p| !p.place.eq_ignore_ascii_case("sh4rk0000/colibri"));
    Ok(all)
}
fn encode(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The official packages with all these words at the start of a word of their names, their
/// comments or their functions. The French of what they are for counts too.
fn ours(words: &[String]) -> Vec<(&'static str, String)> {
    let fits = |name: &str, text: &str, about: &str| {
        let lines = text.lines().map(|l| l.trim_start()).filter(|l| l.starts_with(['#']) || l.starts_with("func "));
        let all = format!("{name} {about} {}", lines.collect::<Vec<_>>().join(" ")).to_lowercase();
        let all: Vec<&str> = all.split(|c: char| !c.is_alphanumeric()).collect();
        words.iter().all(|w| all.iter().any(|x| x.starts_with(w.as_str())))
    };
    let all = official::ALL.iter().map(|(name, text)| (*name, *text, language::say(official::about(text))));
    all.filter(|(name, text, about)| fits(name, text, about)).map(|(name, _, about)| (name, about)).collect()
}

/// Several lines, with the names under each other.
fn show(title: &str, rows: &[(String, String)]) {
    let size = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    println!("{title}");
    for (name, text) in rows {
        // not `println`: these are not messages of ours
        print!("  {}\n", format!("{name:size$}   {text}").trim_end());
    }
    print!("\n");
}

pub fn stars(n: u64) -> String {
    language::say(&if n == 1 { "1 star".to_string() } else { format!("{n} stars") })
}

pub fn find(args: &[String]) {
    // `coli find "guess number"`, `coli find guess-number`: only the words count
    let words: Vec<String> = args.join(" ").to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect();
    let ours = ours(&words);
    if !ours.is_empty() {
        show("Official:", &ours.iter().map(|(n, a)| (n.to_string(), a.clone())).collect::<Vec<_>>());
    }
    let others = search(&words);
    let mut example = ours.first().map(|o| o.0.to_string());
    match &others {
        Ok(all) if !all.is_empty() => {
            show("Made by everybody, on GitHub:", &all.iter().map(|p| (p.place.clone(), format!("{}   {}", stars(p.stars), p.about))).collect::<Vec<_>>());
            example = example.or(Some(all[0].place.clone()));
        }
        Ok(_) if ours.is_empty() => return println!("No package has that. Try another word, or see them all: coli find"),
        Ok(_) => {}
        Err(e) if ours.is_empty() => crate::stop(&format!("Error: {e}")),
        Err(e) => println!("Only the official ones, because of this:\n{e}\n"),
    }
    if let Some(name) = example {
        println!("To get one: coli add {name}");
    }
    if others.is_ok_and(|o| !o.is_empty()) {
        println!("Anybody can publish a package: look at it before you use it.");
    }
    println!("To read them first: {PAGE}");
}
