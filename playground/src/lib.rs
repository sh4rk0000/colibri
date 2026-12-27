//! What the page can call: `room` then `run`.
#![allow(dead_code)]

#[path = "../../src/check.rs"]
mod check;
#[path = "../../src/included.rs"]
mod included;
#[path = "../../src/json.rs"]
mod json;
#[path = "../../src/language.rs"]
pub mod language;
#[path = "../../src/names.rs"]
mod names;
pub mod run;
#[path = "../../src/official.rs"]
mod official;
#[path = "../../src/syntax.rs"]
pub mod syntax;
#[path = "../../src/tidy.rs"]
mod tidy;
pub use tidy::text as tidy_text;
#[path = "../../src/trace.rs"]
pub mod trace;
#[path = "../../src/tree.rs"]
pub mod tree;

use run::{End, Run, World};
use std::path::{Path, PathBuf};

/// What tidy.rs calls for files, that a page doesn't have.
fn print_error(_: &syntax::Files, _: &syntax::Error) {}
fn program(file: Option<&str>, _: &str) -> String {
    file.unwrap_or_default().into()
}

/// The text of an error, like the `coli` command shows it.
fn explain(files: &syntax::Files, e: &syntax::Error) -> String {
    let src = &files.texts[e.file as usize];
    let place = if e.file == 0 { "on".into() } else { format!("in {},", files.names[e.file as usize]) };
    let mut s = language::say(&format!("Error {place} line {}: {}", e.line, e.msg)) + "\n";
    if let Some(text) = src.lines().nth(e.line.saturating_sub(1) as usize) {
        let (n, text) = (e.line.to_string(), text.trim_end());
        let col = (e.col.saturating_sub(1) as usize).min(text.chars().count());
        s += &format!("\n  {n} | {}\n  {} | {}^\n", text.replace('\t', " "), " ".repeat(n.len()), " ".repeat(col));
    }
    if let Some(h) = &e.hint {
        s += &(language::say(&format!("Hint: {h}")) + "\n");
    }
    s
}

/// {}, or the first mistake of a program, for Blockibri.
pub fn mistakes(text: String) -> String {
    let name = Path::new("program.coli");
    let mut files = memory(name, text);
    match syntax::parse(&mut files, name).and_then(check::check) {
        Ok(_) => "{}".into(),
        Err(e) => tree::mistake(&files, &e, &language::say),
    }
}
/// Some steps of a program, for Blockibri. See trace.rs.
pub fn steps(all: &str) -> String {
    let Some((wanted, text)) = trace::Wanted::read(all) else { return "{}".into() };
    let name = Path::new("program.coli");
    let mut files = memory(name, text);
    match syntax::parse(&mut files, name).and_then(check::check) {
        Ok(c) => trace::trace(&c, wanted, |_, _| None),
        Err(e) => tree::mistake(&files, &e, &language::say),
    }
}
/// A program that is not in a file, with the packages.
fn memory(name: &Path, text: String) -> syntax::Files {
    let mut files = syntax::Files::default();
    files.ready.push((name.to_path_buf(), text));
    files.ready.extend(official::ALL.map(|(n, t)| (PathBuf::from(format!("packages/{n}/{n}.coli")), t.to_string())));
    files
}

/// Runs a program. The result: 0 fine, 1 error, 2 it waits for an answer.
pub fn play<W: World>(name: &Path, source: Option<String>, world: W, seed: u64, args: Vec<String>) -> (i32, W, String) {
    let mut files = source.map_or_else(syntax::Files::default, |s| memory(name, s));
    let checked = match syntax::parse(&mut files, name).and_then(check::check) {
        Ok(c) => c,
        Err(e) => return (1, world, explain(&files, &e)),
    };
    let mut r = Run::new(&checked, world, seed, args);
    let (code, text) = match r.run() {
        End::Done | End::Quit => (0, String::new()),
        End::NoAnswer => (2, String::new()),
        End::Fail(line, msg) => {
            let line = r.line(line);
            let (file, line) = ((line >> 20) as usize, line & 0xfffff);
            let place = if line == 0 { String::new() } else if file == 0 { format!(" on line {line}") } else { format!(" in {}, line {line}", files.names[file]) };
            // `msg` is already translated, or is a text of the program that stays as it is
            (1, language::say(&format!("Error{place}: \0")).replace('\0', &msg) + "\n")
        }
    };
    (code, r.world, text)
}

#[cfg(target_arch = "wasm32")]
mod page {
    use super::{run::Game, *};

    #[link(wasm_import_module = "page")]
    extern "C" {
        fn out(p: *const u8, n: usize);
        fn now() -> f64;
        fn wait(seconds: f64);
        /// These two leave their answer with `room`; below 0: there is none.
        fn date() -> i32;
        /// For `game`: a text or the colors that the next function takes, then the function. Below 0: `room`
        /// has the error, else it has the texts that it gives, with a letter number 0 after each one.
        fn game_text(k: usize, p: *const u8, n: usize);
        fn game_colors(p: *const i64, n: usize);
        fn game(name: *const u8, n: usize, numbers: *const f64, count: usize, gives: u32) -> i32;
        fn game_number() -> f64;
        /// Shows the image, and comes back for the next one: 1, or 0 when the window is closed.
        fn game_image(rest: f64) -> i32;
        fn web(a: *const u8, an: usize, m: *const u8, mn: usize, h: *const u8, hn: usize, d: *const u8, dn: usize) -> i32;
    }
    static mut ROOM: Vec<u8> = vec![];
    /// A place where the page writes a text.
    #[no_mangle]
    pub extern "C" fn room(n: usize) -> *mut u8 {
        unsafe {
            ROOM = vec![0; n];
            (*(&raw mut ROOM)).as_mut_ptr()
        }
    }
    fn taken() -> String {
        unsafe { String::from_utf8_lossy(&std::mem::take(&mut *(&raw mut ROOM))).into_owned() }
    }

    struct Page {
        answers: Vec<String>,
        used: usize,
    }
    impl World for Page {
        fn out(&mut self, t: &str) {
            unsafe { out(t.as_ptr(), t.len()) }
        }
        fn ask(&mut self) -> Option<String> {
            self.used += 1;
            self.answers.get(self.used - 1).cloned()
        }
        fn now(&mut self) -> f64 {
            unsafe { now() }
        }
        fn date(&mut self) -> String {
            unsafe { date() };
            taken()
        }
        fn wait(&mut self, s: f64) {
            if self.used >= self.answers.len() {
                unsafe { wait(s) } // else we only run again up to the last answer
            }
        }
        fn web(&mut self, a: &str, m: &str, h: &str, d: &str) -> Result<String, String> {
            let ok = unsafe { web(a.as_ptr(), a.len(), m.as_ptr(), m.len(), h.as_ptr(), h.len(), d.as_ptr(), d.len()) };
            if ok == 0 { Ok(taken()) } else { Err(taken()) }
        }
        fn game(&mut self, name: &str, a: Game) -> Result<(f64, Vec<String>), String> {
            if name == "running" {
                return Ok((unsafe { game_image(a.numbers[0]) } as f64, vec![]));
            }
            unsafe {
                for (k, t) in a.texts.iter().enumerate() {
                    game_text(k, t.as_ptr(), t.len());
                }
                if name == "pixels" {
                    game_colors(a.colors.as_ptr(), a.colors.len());
                }
                if game(name.as_ptr(), name.len(), a.numbers.as_ptr(), a.numbers.len(), a.gives as u32) < 0 {
                    return Err(taken());
                }
                let texts = if matches!(a.gives, 't' | 'T') { taken().split_terminator('\0').map(|t| t.to_string()).collect() } else { vec![] };
                Ok((game_number(), texts))
            }
        }
    }
    /// For Blockibri. `room` holds a program, or a tree of blocks for 1. The answer is JSON: this
    /// gives its size, and `answer` its place. 0: the tree of the program, 1: the program of the
    /// tree, 2: the mistakes of the program, 3: some steps of the program (see trace.rs).
    #[no_mangle]
    pub extern "C" fn blocks(what: i32) -> usize {
        let text = taken();
        let out = match what {
            0 => tree::read_page(&text, &language::say),
            1 => tree::write(&text).unwrap_or_default(),
            2 => mistakes(text),
            _ => steps(&text),
        };
        unsafe {
            ROOM = out.into_bytes();
            (*(&raw const ROOM)).len()
        }
    }
    #[no_mangle]
    pub extern "C" fn answer() -> *const u8 {
        unsafe { (*(&raw const ROOM)).as_ptr() }
    }
    /// `room` holds the name of the language of the messages, like "fr". Before all the others.
    #[no_mangle]
    pub extern "C" fn speak() {
        language::choose(&taken());
    }
    /// `room` holds the program, then the answers given so far, separated by a letter number 0.
    #[no_mangle]
    pub extern "C" fn run(seed: f64) -> i32 {
        let all = taken();
        let mut parts = all.split('\0').map(|s| s.to_string());
        let source = parts.next().unwrap_or_default();
        let page = Page { answers: parts.collect(), used: 0 };
        let (code, mut page, error) = play(Path::new("program.coli"), Some(source), page, seed.to_bits(), vec![]);
        if !error.is_empty() {
            page.out(&format!("\x01{error}"));
        }
        code
    }
}
