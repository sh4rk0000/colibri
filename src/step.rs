//! `coli step`: a program line by line, with its variables, in the terminal. `coli step --debugger` is the
//! same for editors (debugger.rs), and Blockibri has its own way (trace.rs).
//!
//! The interpreter of the web page (playground/src/run.rs) runs the program. What comes from outside (the
//! answers, the time, the pages of the web) is kept: to go back, the program runs again from the start up
//! to the line before, and gets the same things. What it writes in files stays in memory.

use crate::check::Checker;
use crate::run::{End, Game, Run, Steps, World};
use crate::syntax::{Files, Pos};
use crate::trace::NoWindow;
use crate::{language, stop};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::{IsTerminal, Read, Write};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

pub enum Go {
    Into,
    Next,
    Out,
    /// Up to a line, or to another reason to stop.
    On(Option<u32>),
    Back,
    /// Back to the last place that was marked, or to the start.
    BackToMark,
    Quit,
}
/// The one who looks: the terminal or an editor.
pub trait Screen {
    /// Before the line `at`. `problem`: what goes wrong at this line.
    fn stopped(&mut self, run: &Run<Real>, at: Pos, problem: Option<&str>) -> Go;
    /// The program stopped there, but it is too far to look at it.
    fn too_far(&mut self, problem: &str) {
        std::eprintln!("{problem}");
    }
    /// The program is over.
    fn ended(&mut self, run: &Run<Real>) -> Go;
    /// `question`: what the program has just written.
    fn ask(&mut self, question: &str) -> Option<String>;
    /// Called now and then while the program runs. True: the user wants to stop here.
    fn hurry(&mut self) -> bool;
    fn is_marked(&self, _at: Pos) -> bool {
        false
    }
    /// The program starts, maybe again to go back.
    fn begin(&mut self) {}
    fn out(&mut self, _t: &str) {}
}
type Shared<'s> = Rc<RefCell<&'s mut dyn Screen>>;

#[derive(Clone)]
enum Kept {
    Number(f64),
    Text(Result<String, String>),
}
/// The world of a program that is looked at. What it says the first time, it says again.
pub struct Real<'s> {
    screen: Shared<'s>,
    kept: Rc<RefCell<Vec<Kept>>>,
    used: usize,
    /// The waits are not done: the time jumps instead.
    jumped: f64,
    window: NoWindow,
    pub out: Rc<RefCell<String>>,
}
impl Real<'_> {
    fn keep(&mut self, now: impl FnOnce(&mut Self) -> Kept) -> Kept {
        self.used += 1;
        if let Some(k) = self.kept.borrow().get(self.used - 1) {
            return k.clone();
        }
        let k = now(self);
        self.kept.borrow_mut().push(k.clone());
        k
    }
}
impl World for Real<'_> {
    fn out(&mut self, t: &str) {
        self.out.borrow_mut().push_str(t);
        self.screen.borrow_mut().out(t);
    }
    fn ask(&mut self) -> Option<String> {
        let question = self.out.borrow().rsplit('\n').next().unwrap_or("").to_string();
        let answer = self.keep(|w| Kept::Text(w.screen.borrow_mut().ask(&question).ok_or(String::new())));
        let Kept::Text(Ok(t)) = answer else { return None };
        self.out(&format!("{t}\n"));
        Some(t)
    }
    fn now(&mut self) -> f64 {
        let now = |w: &mut Self| Kept::Number(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) + w.jumped);
        if let Kept::Number(n) = self.keep(now) { n } else { 0.0 }
    }
    fn date(&mut self) -> String {
        let now = self.now();
        date(now)
    }
    fn wait(&mut self, seconds: f64) {
        self.jumped += seconds.max(0.0);
    }
    fn web(&mut self, address: &str, method: &str, headers: &str, data: &str) -> Result<String, String> {
        if let Kept::Text(t) = self.keep(|_| Kept::Text(web(address, method, headers, data))) { t } else { Ok(String::new()) }
    }
    fn game(&mut self, name: &str, a: Game) -> Result<(f64, Vec<String>), String> {
        Ok(self.window.game(name, &a))
    }
    fn disk(&mut self, what: char, name: &str) -> Option<Vec<String>> {
        disk(what, name)
    }
}

/// See `World::disk`.
pub fn disk(what: char, name: &str) -> Option<Vec<String>> {
    match what {
        'r' => Some(vec![String::from_utf8_lossy(&std::fs::read(name).ok()?).into_owned()]),
        'd' => std::path::Path::new(name).is_dir().then(Vec::new),
        _ => Some(std::fs::read_dir(name).ok()?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect()),
    }
}

/// Like the function `date` of a program. Rust doesn't know the hour of the place where we are.
fn date(now: f64) -> String {
    use std::ffi::{c_char, c_int};
    extern "C" {
        #[cfg_attr(windows, link_name = "_localtime64")]
        fn localtime(t: *const i64) -> *const [c_int; 9];
        fn strftime(to: *mut c_char, room: usize, how: *const c_char, t: *const [c_int; 9]) -> usize;
    }
    let mut b = [0u8; 64];
    // SAFETY: only this thread asks for the time
    let n = unsafe {
        let t = localtime(&(now as i64));
        if t.is_null() { 0 } else { strftime(b.as_mut_ptr().cast(), 64, c"%Y-%m-%d %H:%M:%S".as_ptr(), t) }
    };
    String::from_utf8_lossy(&b[..n]).into_owned()
}

/// A page, with `curl` like the real programs (included/web.c).
fn web(address: &str, method: &str, headers: &str, data: &str) -> Result<String, String> {
    let mut c = Command::new("curl");
    c.args(["-q", "-sSL", "--globoff", "--max-redirs", "10", "--connect-timeout", "20", "--proto", "=http,https", "--proto-redir", "=http,https"]);
    c.args(["-A", "Colibri", "-w", "\n%{http_code}", "--url", address]);
    if !method.is_empty() {
        c.arg("-X").arg(method);
    }
    let sends = !data.is_empty() || method.starts_with('P');
    if sends {
        c.args(["--data-raw", data]);
    }
    for h in headers.lines().filter(|h| !h.starts_with('@')) {
        c.arg("-H").arg(h);
    }
    let r = c.stdin(Stdio::null()).output().map_err(|_| "this needs the program `curl`, please install it".to_string())?;
    let out = String::from_utf8_lossy(&r.stdout).into_owned();
    let (page, code) = out.rsplit_once('\n').unwrap_or(("", ""));
    let code: u32 = code.parse().unwrap_or(0);
    let shown: String = address.chars().take(200).collect();
    match code {
        404 => Err(format!("\"{shown}\" answered {code} (this page doesn't exist)")),
        400.. => Err(format!("\"{shown}\" answered {code}")),
        _ if r.status.success() => Ok(page.into()),
        _ => Err(format!("can't reach \"{shown}\": wrong address, or no Internet")),
    }
}

/// The interpreter can have mistakes of its own. Nobody who learns should read what Rust says about them.
pub fn our_mistake(say: impl Fn(&str) + Send + Sync + 'static) {
    std::panic::set_hook(Box::new(move |_| {
        say(&language::say("Sorry, this is a mistake of `coli step`, not of your program: to run it without the steps, use `coli run`"));
        std::process::exit(101);
    }));
}

/// About as deep as a real program can go. See `Run::deepest`.
pub fn deepest() -> (u32, usize) {
    (100_000, crate::STACK_END.load(std::sync::atomic::Ordering::Relaxed))
}

/// How many steps we remember to go back.
const MOST: usize = 30_000_000;

struct Walk<'s> {
    screen: Shared<'s>,
    count: usize,
    /// The next place to stop, for sure: before, everything was already seen.
    target: usize,
    go: Go,
    /// How many functions were running where the user said `go`.
    deep: usize,
    /// The same for each step.
    depths: Rc<RefCell<Vec<u32>>>,
    /// The steps at a marked place.
    marked: Rc<RefCell<Vec<usize>>>,
    back: Rc<Cell<Option<usize>>>,
    problem: Option<String>,
}
impl<'s> Steps<Real<'s>> for Walk<'s> {
    fn step(&mut self, run: &Run<Real<'s>>, at: Pos) -> bool {
        self.count += 1;
        if self.count < self.target {
            return true;
        }
        let deep = run.depth();
        if self.depths.borrow().len() < self.count.min(MOST) {
            self.depths.borrow_mut().push(deep as u32);
        }
        let mut stops = self.count == self.target
            || match self.go {
                Go::Into => true,
                Go::Next => deep <= self.deep,
                Go::Out => deep < self.deep,
                Go::On(line) => line == Some(at.line) && at.file == 0,
                Go::Back | Go::BackToMark | Go::Quit => true,
            };
        if self.screen.borrow().is_marked(at) {
            stops = true;
            self.marked.borrow_mut().push(self.count);
        }
        if !stops && self.count % 1024 == 0 {
            stops = self.screen.borrow_mut().hurry();
        }
        if !stops {
            return true;
        }
        self.go = self.screen.borrow_mut().stopped(run, at, self.problem.as_deref());
        self.deep = deep;
        match self.go {
            Go::Back => {
                self.back.set(Some(before(&self.depths.borrow(), self.count, deep)));
                false
            }
            Go::BackToMark => {
                let mut marked = self.marked.borrow_mut();
                marked.retain(|m| *m < self.count);
                self.back.set(Some(marked.last().copied().unwrap_or(1)));
                false
            }
            Go::Quit => false,
            _ => self.problem.is_none(), // nothing comes after
        }
    }
}
/// The line before this one, without the inside of the functions that it called.
fn before(depths: &[u32], count: usize, deep: usize) -> usize {
    let near = count.min(depths.len() + 1);
    (1..near).rev().find(|n| depths[n - 1] as usize <= deep).unwrap_or(1)
}

/// Runs the program until the screen has seen enough. `from`: the first place to stop, 0 for only where
/// the screen wants.
pub fn walk(c: &Checker, names: &[String], screen: &mut dyn Screen, args: &[String], from: usize) {
    let screen: Shared = Rc::new(RefCell::new(screen));
    let seed = crate::random_number();
    let (kept, depths, marked) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(vec![])));
    let mut target = from;
    let mut problem: Option<String> = None;
    loop {
        screen.borrow_mut().begin();
        let world = Real { screen: screen.clone(), kept: kept.clone(), used: 0, jumped: 0.0, window: NoWindow::default(), out: Default::default() };
        let back = Rc::new(Cell::new(None));
        let mut run = Run::new(c, world, seed, args.to_vec());
        run.deepest = deepest();
        let go = Go::On(None);
        run.steps = Some(Box::new(Walk { screen: screen.clone(), count: 0, target, go, deep: 0, depths: depths.clone(), marked: marked.clone(), back: back.clone(), problem: problem.take() }));
        let end = run.run();
        if let Some(n) = back.get() {
            target = n;
            continue;
        }
        let seen = depths.borrow().len();
        match end {
            End::Fail(line, msg) => {
                // again up to this line, to see everything at the moment of the mistake
                let line = run.line(line);
                let text = if line >> 20 == 0 { format!("Error on line {line}: \0") } else { format!("Error in {}, line {}: \0", names[(line >> 20) as usize], line & 0xfffff) };
                target = seen;
                let text = language::say(&text).replace('\0', &msg); // already translated, or from the program
                if seen == 0 || seen >= MOST {
                    screen.borrow_mut().too_far(&text);
                    return;
                }
                problem = Some(text);
            }
            End::Done | End::NoAnswer => match screen.borrow_mut().ended(&run) {
                Go::Back => target = before(&depths.borrow(), seen + 1, 0),
                _ => return,
            },
            End::Quit => return,
        }
    }
}

// ------------------------------------------------------------------ the terminal

const KEYS: &str = "Enter: next line   i: into the function   o: out of it   b: back   7 Enter: go to line 7   g: go on   q: quit";

struct Terminal<'f> {
    files: &'f Files,
    keyboard: Keyboard,
    /// What the variables were at the last stop.
    old: HashMap<String, String>,
    color: bool,
    steps: usize,
}
impl Terminal<'_> {
    fn say(&self, t: &str) {
        let end = if self.keyboard.raw { "\r\n" } else { "\n" };
        let mut out = std::io::stdout().lock();
        let _ = out.write_all((t.replace('\n', end) + end).as_bytes()).and_then(|_| out.flush());
    }
    fn paint(&self, color: &str, t: &str) -> String {
        if self.color { format!("\x1b[{color}m{t}\x1b[0m") } else { t.into() }
    }
    /// The variables, one on each line; those that just changed have a star.
    fn values(&mut self, run: &Run<Real>, room: usize) -> Vec<String> {
        let calls = run.calls();
        let mut now = HashMap::new();
        let mut all = vec![];
        let mut add = |title: String, call: usize, old: &HashMap<String, String>| {
            let v = run.variables(call);
            if !v.is_empty() {
                all.push((title, false));
            }
            for (name, v) in v {
                let text = run.brief(&v, room.saturating_sub(name.chars().count() + 5).max(10)).replace('\n', "\\n");
                let place = format!("{call} {} {name}", if call > 0 { &calls[call - 1].0 } else { "" });
                let new = !old.is_empty() && old.get(&place) != Some(&text);
                all.push((format!("{} {name} = {text}", if new { "*" } else { " " }), new));
                now.insert(place, text);
            }
        };
        if let Some((name, from)) = calls.last() {
            add(language::say(&format!("in {name}, called on line {}", from.line)), calls.len(), &self.old);
        }
        add(language::say("the main program"), 0, &self.old);
        self.old = now;
        let cut = |t: String| if t.chars().count() > room { t.chars().take(room).collect() } else { t };
        all.into_iter().map(|(t, new)| (cut(t), new)).map(|(t, new)| if new { self.paint("1;33", &t) } else { t }).collect()
    }
    fn draw(&mut self, run: &Run<Real>, at: Option<Pos>, problem: Option<&str>) {
        let (wide, high) = if self.keyboard.raw { size() } else { (100, 24) };
        let left = (wide / 2).clamp(30, 70);
        let file = at.map_or(0, |a| a.file as usize);
        let rows = high.saturating_sub(12).clamp(5, 30);
        let lines: Vec<&str> = self.files.texts[file].lines().collect();
        let here = at.map_or(lines.len(), |a| a.line as usize);
        let first = here.saturating_sub(rows / 2 + 1).min(lines.len().saturating_sub(rows));
        let values = self.values(run, wide.saturating_sub(left + 2));
        let mut out = String::new();
        if self.color {
            out += "\x1b[H\x1b[2J";
        }
        out += &format!("{}\n\n", self.files.names[file]);
        for i in 0..rows.max(values.len().min(rows + 6)) {
            let n = first + i + 1;
            let mut t = lines.get(n - 1).filter(|_| i < rows).map_or(String::new(), |l| format!("{} {n:>3}  {}", if at.is_some() && n == here { ">" } else { " " }, l.replace('\t', " ")));
            if t.chars().count() > left {
                t = t.chars().take(left - 3).chain("...".chars()).collect();
            }
            let space = " ".repeat(left + 2 - t.chars().count());
            let t = if at.is_some() && n == here { self.paint("1;7", &t) } else { t };
            let side = values.get(i).map_or("", |v| v);
            out += if side.is_empty() { t.trim_end().to_string() } else { t + &space + side }.as_str();
            out.push('\n');
        }
        let shown = run.world.out.borrow();
        if !shown.is_empty() {
            let last: Vec<&str> = shown.lines().collect();
            out += &format!("\n{}\n", self.paint("36", &language::say("what it shows:")));
            for l in &last[last.len().saturating_sub(5)..] {
                out += &format!("  {l}\n");
            }
        }
        if let Some(p) = problem {
            out += &format!("\n{}\n", self.paint("1;31", p));
        } else if at.is_none() {
            out += &format!("\n{}\n", language::say("The program is finished. b: back   q: quit"));
        }
        if self.steps == 1 || self.color {
            out += &format!("\n{}", self.paint("2", &language::say(KEYS)));
        }
        self.say(out.trim_end_matches('\n'));
    }
    fn choose(&mut self) -> Go {
        let mut number = String::new();
        loop {
            match self.keyboard.key() {
                None | Some('q' | '\u{3}' | '\u{4}') => return Go::Quit,
                Some(d) if d.is_ascii_digit() && number.len() < 6 => {
                    number.push(d);
                    if self.color {
                        print!("{d}");
                        let _ = std::io::stdout().flush();
                    }
                }
                Some('\n' | '\r') if !number.is_empty() => return Go::On(number.parse().ok()),
                Some('\n' | '\r' | ' ' | 'n' | DOWN) => return Go::Next,
                Some('i' | RIGHT) => return Go::Into,
                Some('o') => return Go::Out,
                Some('b' | LEFT | UP) => return Go::Back,
                Some('g') => return Go::On(None),
                _ => number.clear(),
            }
        }
    }
}
impl Screen for Terminal<'_> {
    fn stopped(&mut self, run: &Run<Real>, at: Pos, problem: Option<&str>) -> Go {
        self.steps += 1;
        self.draw(run, Some(at), problem);
        match self.choose() {
            Go::Out if run.depth() == 0 => Go::Next, // out of nothing: a game would go on for ever
            go => go,
        }
    }
    fn ended(&mut self, run: &Run<Real>) -> Go {
        self.draw(run, None, None);
        loop {
            match self.choose() {
                Go::Back => return Go::Back,
                Go::Quit => return Go::Quit,
                _ => {}
            }
        }
    }
    fn ask(&mut self, question: &str) -> Option<String> {
        self.say(&format!("\n{}", language::say("The program asks something. Your answer, then Enter:")));
        print!("{question}");
        let _ = std::io::stdout().flush();
        let answer = self.keyboard.line();
        if !self.keyboard.raw {
            self.say("");
        }
        answer
    }
    fn hurry(&mut self) -> bool {
        self.keyboard.raw && self.keyboard.waits() && self.keyboard.key().is_some()
    }
}

const UP: char = '\u{f700}';
const DOWN: char = '\u{f701}';
const LEFT: char = '\u{f702}';
const RIGHT: char = '\u{f703}';

/// One key at a time when it is a real keyboard.
struct Keyboard {
    raw: bool,
    before: system::Mode,
    /// What came with the last key: an arrow is three letters.
    more: RefCell<VecDeque<u8>>,
}
impl Keyboard {
    fn new() -> Keyboard {
        let before = system::raw();
        Keyboard { raw: before.is_some(), before: before.unwrap_or(system::NONE), more: Default::default() }
    }
    fn byte(&self) -> Option<u8> {
        let mut more = self.more.borrow_mut();
        if more.is_empty() {
            let mut b = [0; 8192];
            let n = std::io::stdin().read(&mut b).ok()?;
            more.extend(&b[..n]);
        }
        more.pop_front()
    }
    fn letter(&self) -> Option<char> {
        let first = self.byte()?;
        let more = match first {
            0..0xC0 => 0,
            0xC0..0xE0 => 1,
            0xE0..0xF0 => 2,
            _ => 3,
        };
        let mut b = vec![first];
        for _ in 0..more {
            b.push(self.byte()?);
        }
        String::from_utf8_lossy(&b).chars().next()
    }
    fn waits(&self) -> bool {
        !self.more.borrow().is_empty() || self.raw && system::waits()
    }
    fn key(&self) -> Option<char> {
        let c = self.letter()?;
        if c != '\u{1b}' || !self.waits() {
            return Some(c);
        }
        self.letter()?;
        Some(match self.letter()? {
            'A' => UP,
            'B' => DOWN,
            'C' => RIGHT,
            'D' => LEFT,
            _ => '\0',
        })
    }
    /// A whole answer. The terminal doesn't show it by itself.
    fn line(&self) -> Option<String> {
        let mut t = String::new();
        let show = |s: &str| {
            if self.raw {
                print!("{s}");
                let _ = std::io::stdout().flush();
            }
        };
        loop {
            match self.letter() {
                None if t.is_empty() => return None,
                None | Some('\n' | '\r') => break,
                Some('\u{3}') => return None,
                Some('\u{7f}' | '\u{8}') => {
                    if t.pop().is_some() {
                        show("\u{8} \u{8}");
                    }
                }
                Some(c) if c >= ' ' => {
                    t.push(c);
                    show(&c.to_string());
                }
                _ => {}
            }
        }
        show("\r\n");
        Some(t)
    }
}
impl Drop for Keyboard {
    fn drop(&mut self) {
        if self.raw {
            system::put_back(&self.before);
        }
    }
}
fn size() -> (usize, usize) {
    system::size().filter(|s| s.0 > 20 && s.1 > 5).map_or((80, 24), |s| (s.0 as usize, s.1 as usize))
}

#[cfg(unix)]
mod system {
    use std::ffi::{c_int, c_short, c_ulong, c_void};
    /// How the terminal was; it is only kept, and given back.
    pub type Mode = [u64; 32];
    pub const NONE: Mode = [0; 32];
    #[repr(C)]
    struct Poll {
        file: c_int,
        wanted: c_short,
        found: c_short,
    }
    #[cfg(target_os = "macos")]
    const SIZE: c_ulong = 0x4008_7468;
    #[cfg(not(target_os = "macos"))]
    const SIZE: c_ulong = 0x5413;
    #[cfg(target_os = "macos")]
    type Count = std::ffi::c_uint;
    #[cfg(not(target_os = "macos"))]
    type Count = c_ulong;
    extern "C" {
        fn tcgetattr(file: c_int, mode: *mut c_void) -> c_int;
        fn tcsetattr(file: c_int, when: c_int, mode: *const c_void) -> c_int;
        fn cfmakeraw(mode: *mut c_void);
        fn poll(files: *mut Poll, n: Count, milliseconds: c_int) -> c_int;
        fn ioctl(file: c_int, what: c_ulong, ...) -> c_int;
    }
    // SAFETY, for all: a `Mode` is much bigger than the one of any system, and the others are tiny
    pub fn raw() -> Option<Mode> {
        let mut before = NONE;
        unsafe {
            if tcgetattr(0, before.as_mut_ptr().cast()) != 0 {
                return None;
            }
            let mut mode = before;
            cfmakeraw(mode.as_mut_ptr().cast());
            tcsetattr(0, 0, mode.as_ptr().cast());
        }
        Some(before)
    }
    pub fn put_back(mode: &Mode) {
        unsafe {
            tcsetattr(0, 0, mode.as_ptr().cast());
        }
    }
    pub fn waits() -> bool {
        let mut p = Poll { file: 0, wanted: 1, found: 0 };
        unsafe { poll(&mut p, 1, 0) > 0 }
    }
    pub fn size() -> Option<(u16, u16)> {
        let mut s = [0u16; 4];
        (unsafe { ioctl(1, SIZE, s.as_mut_ptr()) } == 0).then_some((s[1], s[0]))
    }
}
#[cfg(windows)]
mod system {
    use std::ffi::{c_int, c_void};
    pub type Mode = u32;
    pub const NONE: Mode = 0;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> c_int;
        fn SetConsoleMode(handle: *mut c_void, mode: u32) -> c_int;
        fn GetConsoleScreenBufferInfo(handle: *mut c_void, info: *mut [i16; 11]) -> c_int;
    }
    extern "C" {
        fn _kbhit() -> c_int;
    }
    const IN: u32 = -10i32 as u32;
    const OUT: u32 = -11i32 as u32;
    // SAFETY, for all: simple numbers that the system fills
    pub fn raw() -> Option<Mode> {
        let (mut before, mut out) = (0, 0);
        unsafe {
            if GetConsoleMode(GetStdHandle(IN), &mut before) == 0 {
                return None;
            }
            SetConsoleMode(GetStdHandle(IN), (before & !7) | 0x200); // no Ctrl+C, no whole lines, not shown; arrows like elsewhere
            if GetConsoleMode(GetStdHandle(OUT), &mut out) != 0 {
                SetConsoleMode(GetStdHandle(OUT), out | 4); // colors
            }
        }
        Some(before)
    }
    pub fn put_back(mode: &Mode) {
        unsafe {
            SetConsoleMode(GetStdHandle(IN), *mode);
        }
    }
    pub fn waits() -> bool {
        unsafe { _kbhit() != 0 }
    }
    pub fn size() -> Option<(u16, u16)> {
        let mut s = [0i16; 11];
        (unsafe { GetConsoleScreenBufferInfo(GetStdHandle(OUT), &mut s) } != 0).then_some(((s[7] - s[5] + 1) as u16, (s[8] - s[6] + 1) as u16))
    }
}

pub fn start(args: &[String]) {
    if args.first().is_some_and(|a| a == "--debugger") {
        return crate::debugger::start();
    }
    let file = crate::command::program(args.first().map(|a| a.as_str()), "step");
    let (c, files) = crate::load(&file);
    if let Some(what) = cannot(&c, &files) {
        stop(&format!("Error: `{what}` doesn't work step by step\nHint: use `print` to see the values, with coli watch {file}"));
    }
    if has_window(&files) {
        eprintln!("{WINDOW}");
    }
    let color = std::io::stdout().is_terminal() && std::io::stdin().is_terminal();
    let keyboard = Keyboard::new();
    let (raw, before) = (keyboard.raw, keyboard.before);
    our_mistake(move |t| {
        if raw {
            system::put_back(&before);
        }
        std::eprintln!("\n{t}");
    });
    let mut t = Terminal { files: &files, keyboard, old: HashMap::new(), color, steps: 0 };
    walk(&c, &files.names, &mut t, &args[1..], 1);
}
pub const WINDOW: &str = "Step by step, the window is not shown: no key is down, and the mouse is at 0, 0.";
fn uses(files: &Files, module: &str) -> bool {
    files.names.iter().zip(&files.included).any(|(n, i)| *i && n == module)
}
pub fn has_window(files: &Files) -> bool {
    uses(files, "game")
}
/// What the interpreter doesn't do is said before starting.
pub fn cannot(c: &Checker, files: &Files) -> Option<&'static str> {
    use crate::gen::{walk_all, Node};
    use crate::syntax::{Expr, Kind};
    let mut found = ["store"].into_iter().find(|m| uses(files, m));
    let program = c.program();
    walk_all(c, &program, &mut |_, n| {
        let Node::Expr(Expr { kind: Kind::Call(f, _), .. }) = n else { return };
        if f == "_site_open" {
            found = Some("web.serve");
        } else if f.starts_with("_net_") || f.starts_with("_udp_") {
            found = found.or(Some("net"));
        }
    });
    found
}
