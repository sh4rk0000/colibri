//! A program step by step, for Blockibri: the interpreter (playground/src/run.rs) runs it from the start,
//! and gives what happens at some of its steps, that the page shows as slowly as it wants. For the next
//! ones it runs again from the start: with the same answers and the same luck, the same things happen.

use crate::check::Checker;
use crate::run::{End, Game, Run, Steps, World, K, V};
use crate::syntax::Pos;
use crate::tree::quote;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// After that many steps, going back to the start each time would be long.
const FAR: usize = 3_000_000;

/// What the page asks for.
pub struct Wanted {
    pub answers: Vec<String>,
    pub seed: f64,
    /// The seconds since 1970 and the text of `date`, the same each time.
    pub time: f64,
    pub date: String,
    /// The steps already shown, and how many more.
    pub from: usize,
    pub count: usize,
}
impl Wanted {
    /// "seed time from count date", a letter number 0, the program, then the answers after others.
    pub fn read(all: &str) -> Option<(Wanted, String)> {
        let mut parts = all.split('\0');
        let mut head = parts.next()?.splitn(5, ' ');
        let mut number = || head.next()?.parse::<f64>().ok();
        let (seed, time, from, count) = (number()?, number()?, number()? as usize, number()? as usize);
        let date = head.next()?.to_string();
        let program = parts.next()?.to_string();
        Some((Wanted { answers: parts.map(|p| p.to_string()).collect(), seed, time, date, from, count }, program))
    }
}

/// A window that nobody sees: the keys are up, and the images go on.
pub struct NoWindow(f64, f64);
impl Default for NoWindow {
    fn default() -> Self {
        NoWindow(800.0, 600.0)
    }
}
impl NoWindow {
    pub fn game(&mut self, name: &str, a: &Game) -> (f64, Vec<String>) {
        let n = |i: usize| a.numbers.get(i).copied().unwrap_or(0.0);
        match name {
            "open" => (self.0, self.1) = (n(0), n(1)),
            "running" => return (1.0, vec![]),
            "size" => return (if n(0) != 0.0 { self.0 } else { self.1 }, vec![]),
            "text_width" => return (a.texts[0].chars().count() as f64 * n(0) * 0.6, vec![]),
            "image_size" => return (64.0, vec![]),
            "pixel" => return (0.0, vec!["#000000".into()]),
            _ => {}
        }
        (0.0, vec![])
    }
}

struct Page {
    wanted: Rc<Wanted>,
    used: usize,
    clock: f64,
    out: Rc<RefCell<String>>,
    window: NoWindow,
    disk: fn(char, &str) -> Option<Vec<String>>,
}
impl World for Page {
    fn out(&mut self, t: &str) {
        self.out.borrow_mut().push_str(t);
    }
    fn ask(&mut self) -> Option<String> {
        self.used += 1;
        self.wanted.answers.get(self.used - 1).cloned()
    }
    fn now(&mut self) -> f64 {
        self.clock += 0.001;
        self.wanted.time + self.clock
    }
    fn date(&mut self) -> String {
        self.wanted.date.clone()
    }
    fn wait(&mut self, seconds: f64) {
        self.clock += seconds.max(0.0);
    }
    fn web(&mut self, _: &str, _: &str, _: &str, _: &str) -> Result<String, String> {
        Err("pages of the web can't be read step by step here".into())
    }
    fn game(&mut self, name: &str, a: Game) -> Result<(f64, Vec<String>), String> {
        Ok(self.window.game(name, &a))
    }
    fn disk(&mut self, what: char, name: &str) -> Option<Vec<String>> {
        (self.disk)(what, name)
    }
}

struct Look {
    wanted: Rc<Wanted>,
    out: Rc<RefCell<String>>,
    steps: Rc<RefCell<Vec<String>>>,
    seen: usize,
    full: Rc<Cell<bool>>,
}
impl<W: World> Steps<W> for Look {
    fn step(&mut self, run: &Run<W>, at: Pos) -> bool {
        self.seen += 1;
        if self.seen <= self.wanted.from {
            self.out.borrow_mut().clear();
            return true;
        }
        if self.seen > self.wanted.from + self.wanted.count || self.seen > FAR {
            self.full.set(true);
            return false;
        }
        let calls = run.calls();
        let mut s = format!("{{\"line\":{},\"file\":{},\"calls\":[", at.line, at.file);
        for (i, c) in calls.iter().enumerate().skip(calls.len().saturating_sub(20)) {
            s += if i > 0 && !s.ends_with('[') { "," } else { "" };
            quote(&c.0, &mut s);
        }
        s += "],\"out\":";
        quote(&self.out.take(), &mut s);
        s += ",\"main\":";
        variables(run, 0, &mut s);
        s += ",\"inside\":";
        if calls.is_empty() { s += "[]" } else { variables(run, calls.len(), &mut s) }
        self.steps.borrow_mut().push(s + "}");
        true
    }
}
pub fn kind_name(v: &V) -> &'static str {
    match v.kind() {
        K::I | K::F => "number",
        K::B => "bool",
        K::T => "text",
        K::L => "list",
        K::M => "map",
        K::O => "thing",
        K::N => "function",
    }
}
fn variables<W: World>(run: &Run<W>, call: usize, s: &mut String) {
    s.push('[');
    for (i, (name, v)) in run.variables(call).iter().take(60).enumerate() {
        *s += if i > 0 { "," } else { "" };
        *s += "{\"name\":";
        quote(name, s);
        *s += &format!(",\"kind\":\"{}\",\"value\":", kind_name(v));
        quote(&run.brief(v, 120), s);
        let inside = if matches!(v.kind(), K::L | K::M | K::O) { run.inside(v, 13) } else { vec![] };
        *s += ",\"inside\":[";
        for (i, (name, x)) in inside.iter().enumerate() {
            *s += if i > 0 { ",[" } else { "[" };
            quote(name, s);
            s.push(',');
            quote(&run.brief(x, 40), s);
            s.push(']');
        }
        *s += "]}";
    }
    s.push(']');
}

/// {"steps": [...], "end": "more", "done", "ask", "far" or "fail", "out": the text after the last step}
pub fn trace(c: &Checker, wanted: Wanted, disk: fn(char, &str) -> Option<Vec<String>>, deepest: Option<(u32, usize)>) -> String {
    let (out, steps, full) = (Rc::new(RefCell::new(String::new())), Rc::new(RefCell::new(vec![])), Rc::new(Cell::new(false)));
    let (seed, last, wanted) = (wanted.seed.to_bits(), wanted.from + wanted.count, Rc::new(wanted));
    let world = Page { wanted: wanted.clone(), used: 0, clock: 0.0, out: out.clone(), window: NoWindow::default(), disk };
    let mut run = Run::new(c, world, seed, vec![]);
    run.deepest = deepest.unwrap_or(run.deepest);
    run.steps = Some(Box::new(Look { wanted, out: out.clone(), steps: steps.clone(), seen: 0, full: full.clone() }));
    let end = run.run();
    let mut s = format!("{{\"steps\":[{}],\"out\":", steps.borrow().join(","));
    quote(&out.borrow(), &mut s);
    s += ",\"end\":";
    match end {
        End::Fail(line, msg) => {
            let line = run.line(line);
            s += &format!("\"fail\",\"line\":{},\"file\":{},\"message\":", line & 0xfffff, line >> 20);
            quote(&msg, &mut s);
        }
        End::NoAnswer => s += "\"ask\"",
        _ if full.get() => s += if last > FAR { "\"far\"" } else { "\"more\"" },
        _ => s += "\"done\"",
    }
    s + "}"
}
