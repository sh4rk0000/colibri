//! The messages in the language of the user. In the code they are all in English, and nothing
//! has to be done to add one: at the very last moment, `say` looks for the English sentence in
//! the table of the language (languages/fr.txt), with its holes, and gives the translation.
//! What is not in the table stays in English.

use std::sync::OnceLock;

/// To add a language: put its file here. The name is the one of LANG and COLIBRI_LANG.
pub const ALL: &[(&str, &str)] = &[("es", include_str!("../languages/es.txt")), ("fr", include_str!("../languages/fr.txt"))];

#[derive(PartialEq)]
pub enum Part<'a> {
    Text(&'a str),
    /// its name, and the list that translates it
    Hole(&'a str, &'a str),
}
struct Entry<'a> {
    /// The title above it, without { }.
    title: &'a str,
    is_list: bool,
    key: Vec<Part<'a>>,
    says: Vec<Part<'a>>,
}
pub struct Language {
    entries: Vec<Entry<'static>>,
}

/// Cuts "`{name}` is {kind}" at its holes. Other braces are only braces.
pub fn parts(mut t: &str) -> Vec<Part<'_>> {
    let mut out = vec![];
    let mut from = 0;
    while let Some(open) = t[from..].find('{').map(|i| from + i) {
        let name = t[open + 1..].split('}').next().unwrap();
        let fine = name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        if !fine || open + 1 + name.len() == t.len() {
            from = open + 1;
            continue;
        }
        if open > 0 {
            out.push(Part::Text(&t[..open]));
        }
        out.push(Part::Hole(name, name.trim_end_matches(|c: char| c.is_ascii_digit())));
        t = &t[open + name.len() + 2..];
        from = 0;
    }
    if !t.is_empty() {
        out.push(Part::Text(t));
    }
    out
}

/// What is in a file of languages/: (title, is it a list, English, translation).
pub fn read(text: &str) -> impl Iterator<Item = (&str, bool, &str, &str)> {
    let (mut title, mut key) = ("", "");
    text.lines().filter_map(move |l| {
        if let Some(says) = l.strip_prefix("    ") {
            let name = title.trim_start_matches('{').trim_end_matches('}');
            return Some((name, name != title, key, says));
        }
        match l.strip_prefix("== ").and_then(|t| t.strip_suffix(" ==")) {
            Some(t) => title = t,
            None => key = l, // or a comment, or nothing: no translation follows
        }
        None
    })
}

impl Language {
    fn new(text: &'static str) -> Language {
        let entries = read(text).map(|(title, is_list, key, says)| Entry { title, is_list, key: parts(key), says: parts(says) });
        Language { entries: entries.collect() }
    }

    /// The translation, and how many letters of the English were recognized.
    /// `list` is the title of a list, or "message" for all the messages.
    fn find(&self, list: &str, t: &str) -> Option<(usize, String)> {
        let inside = |e: &&Entry| if e.is_list { e.title == list } else { list == "message" };
        let mut best: Option<(usize, String)> = None;
        for e in self.entries.iter().filter(inside) {
            let Some((n, holes)) = self.fit(&e.key, t) else { continue };
            if best.as_ref().is_some_and(|b| b.0 >= n) {
                continue;
            }
            let says = e.says.iter().map(|p| match p {
                Part::Text(t) => t,
                Part::Hole(name, _) => holes.iter().find(|h| h.0 == *name).map_or("", |h| h.1.as_str()),
            });
            best = Some((n, says.collect()));
        }
        best
    }
    /// What is in each hole, already translated. A hole takes as little as possible, and the last one the rest.
    fn fit<'a>(&self, key: &[Part<'a>], t: &str) -> Option<(usize, Vec<(&'a str, String)>)> {
        let mut rest = t;
        let mut n = 0;
        let mut holes = vec![];
        let mut hole: Option<(&str, &str)> = None;
        for (i, p) in key.iter().enumerate() {
            match p {
                Part::Hole(name, list) => hole = Some((name, list)),
                Part::Text(x) => {
                    let at = match hole {
                        None => rest.starts_with(x).then_some(0)?,
                        Some(_) if i + 1 == key.len() => rest.ends_with(x).then(|| rest.len() - x.len())?,
                        Some(_) => rest.find(x)?,
                    };
                    if let Some((name, list)) = hole.take() {
                        n += self.fill(&mut holes, name, list, &rest[..at]);
                    }
                    n += x.len();
                    rest = &rest[at + x.len()..];
                }
            }
        }
        match hole {
            Some((name, list)) => n += self.fill(&mut holes, name, list, rest),
            None if !rest.is_empty() => return None,
            None => {}
        }
        Some((n, holes))
    }
    fn fill<'a>(&self, holes: &mut Vec<(&'a str, String)>, name: &'a str, list: &str, t: &str) -> usize {
        let (n, says) = self.find(list, t).unwrap_or((0, t.to_string()));
        holes.push((name, says));
        n
    }

    /// One message.
    pub fn say(&self, t: &str) -> String {
        self.find("message", t).map_or_else(|| t.to_string(), |f| f.1)
    }
}

/// None is English.
static CHOSEN: OnceLock<Option<Language>> = OnceLock::new();

/// "fr", "fr_FR.UTF-8" and "fr-FR" are all French. A language that is not there is English.
pub fn named(name: &str) -> Option<Language> {
    known(name).map(|l| Language::new(l.1))
}
fn known(name: &str) -> Option<&'static (&'static str, &'static str)> {
    let short = name.split(|c: char| !c.is_ascii_alphabetic()).next()?.to_ascii_lowercase();
    ALL.iter().find(|l| l.0 == short)
}
/// The short name of the language of the user, for the page of `coli blocks`.
#[allow(dead_code)]
pub fn current() -> &'static str {
    system().and_then(|n| known(&n)).map_or("en", |l| l.0)
}
/// For the web page, before the first message: there is no system there.
#[allow(dead_code)]
pub fn choose(name: &str) {
    let _ = CHOSEN.set(named(name));
}
/// A message in the language of the user.
pub fn say(t: &str) -> String {
    match CHOSEN.get_or_init(|| system().and_then(|n| named(&n))) {
        Some(l) => l.say(t),
        None => t.to_string(),
    }
}
/// Several lines: each one is a message, with its spaces in front.
pub fn lines(t: &str) -> String {
    let one = |l: &str| {
        let words = l.trim();
        let from = l.len() - l.trim_start().len();
        if words.is_empty() { l.to_string() } else { l[..from].to_string() + &say(words) + &l[from + words.len()..] }
    };
    t.split_inclusive('\n').map(one).collect()
}

/// The language of the user: COLIBRI_LANG, else that of the system. The same as in runtime/colibri.c.
fn system() -> Option<String> {
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
    let first = var("COLIBRI_LANG");
    #[cfg(target_os = "windows")]
    return first.or_else(windows);
    // on a Mac, LANG often says only the country
    #[cfg(target_os = "macos")]
    return first.or_else(|| var("LC_ALL")).or_else(|| var("LC_MESSAGES")).or_else(mac);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return first.or_else(|| var("LC_ALL")).or_else(|| var("LC_MESSAGES")).or_else(|| var("LANG"));
}

/// The first language of the settings.
#[cfg(target_os = "macos")]
fn mac() -> Option<String> {
    use std::ffi::{c_char, c_int, c_long, c_void, CStr};
    extern "C" {
        fn dlopen(name: *const c_char, how: c_int) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const UTF8: u32 = 0x0800_0100;
    // loaded only when there is something to say, because it takes a few milliseconds
    unsafe {
        let lib = dlopen(c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation".as_ptr(), 1);
        let find = |name: &CStr| Some(dlsym(lib, name.as_ptr())).filter(|f| !lib.is_null() && !f.is_null());
        let languages: extern "C" fn() -> *const c_void = std::mem::transmute(find(c"CFLocaleCopyPreferredLanguages")?);
        let count: extern "C" fn(*const c_void) -> c_long = std::mem::transmute(find(c"CFArrayGetCount")?);
        let item: extern "C" fn(*const c_void, c_long) -> *const c_void = std::mem::transmute(find(c"CFArrayGetValueAtIndex")?);
        let text: extern "C" fn(*const c_void, *mut c_char, c_long, u32) -> u8 = std::mem::transmute(find(c"CFStringGetCString")?);
        let all = languages();
        let mut name = [0 as c_char; 64];
        let there = !all.is_null() && count(all) > 0 && text(item(all, 0), name.as_mut_ptr(), 64, UTF8) != 0;
        there.then(|| CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned())
    }
}
#[cfg(target_os = "windows")]
fn windows() -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn LCIDToLocaleName(id: u32, name: *mut u16, room: i32, how: u32) -> i32;
    }
    let mut name = [0u16; 85];
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, name.as_mut_ptr(), 85, 0) };
    (n > 1).then(|| String::from_utf16_lossy(&name[..n as usize - 1]))
}

// ------------------------------------------------------------------ compiled programs

/// The tables that go in a program, in C: only the messages of the runtime and of these modules.
/// See `translate` in runtime/colibri.c, that reads them.
///
/// For each message: a letter for its list ('.' for a message, '!' for what goes around it),
/// its whole size in two bytes (the second counts 200), the English, a 0, the translation, a 0. A hole is a 1 then the letter of its list ('-': none)
/// in the English, and a 1 then its number ('0' is the first) in the translation.
pub fn for_programs(modules: &[&str]) -> String {
    let mut out = String::from("static const char *const languages[][2] = {\n");
    for (name, text) in ALL {
        let all: Vec<_> = read(text).collect();
        let mut lists: Vec<&str> = all.iter().filter(|e| e.1).map(|e| e.0).collect();
        lists.dedup();
        let letter = |list: &str| lists.iter().position(|l| *l == list).map_or('-', |n| (b'A' + n as u8) as char);
        let mut used: Vec<_> = all.iter().filter(|e| !e.1 && (e.0 == "errors" || e.0 == "program" || modules.contains(&e.0))).collect();
        out += &format!("{{\"{name}\",");
        let mut i = 0;
        while let Some((title, is_list, key, says)) = used.get(i) {
            i += 1;
            let mut line = String::new();
            let mut names = vec![];
            for p in parts(key) {
                match p {
                    Part::Text(t) => line += t,
                    Part::Hole(name, list) => {
                        names.push(name);
                        line.extend(['\x01', letter(list)]);
                        // this list comes too
                        if !used.iter().any(|e| e.1 && e.0 == list) {
                            used.extend(all.iter().filter(|e| e.1 && e.0 == list));
                        }
                    }
                }
            }
            line.push('\0');
            for p in parts(says) {
                match p {
                    Part::Text(t) => line += t,
                    Part::Hole(name, _) => {
                        let n = names.iter().position(|x| *x == name).unwrap_or(0);
                        line.extend(['\x01', (b'0' + n as u8) as char]);
                    }
                }
            }
            let size = line.len() + 4; // with the 0 at the end
            let list = if *is_list { letter(title) } else if *title == "errors" { '!' } else { '.' };
            out += &format!("\n\"{list}\\{:03o}\\{:03o}", size % 200, size / 200);
            for c in line.chars() {
                match c {
                    '\0' => out += "\\000",
                    '\x01' => out += "\\001",
                    '"' | '\\' => out.extend(['\\', c]),
                    c => out.push(c),
                }
            }
            out += "\\000\"";
        }
        out += "\"\"},\n";
    }
    out + "};\n"
}

/// The words of runtime/page.js, for the pages of `coli build --web`: {"fr": {"English": "French"}}
#[allow(dead_code)]
pub fn for_pages() -> String {
    let text = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
    let one = |(name, all): &(&str, &str)| {
        let words: Vec<_> = read(all).filter(|e| e.0 == "a page").map(|e| format!("{}: {}", text(e.2), text(e.3))).collect();
        format!("{}: {{{}}}", text(name), words.join(", "))
    };
    format!("{{{}}}", ALL.iter().map(one).collect::<Vec<_>>().join(", "))
}
