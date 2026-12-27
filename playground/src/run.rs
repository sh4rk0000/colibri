//! Runs a typed program directly. It must do exactly what the C program does: the tests of the
//! real compiler are also run here (see tests/same.rs).

use crate::check::*;
use crate::syntax::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const BIG: &str = "this whole number is too big (the limit is about 9 billion billion)";

/// What the page gives to a program.
pub trait World {
    fn out(&mut self, t: &str);
    /// None: nobody answered yet, the program must stop here.
    fn ask(&mut self) -> Option<String>;
    fn now(&mut self) -> f64;
    fn date(&mut self) -> String;
    fn wait(&mut self, seconds: f64);
    fn web(&mut self, address: &str, method: &str, headers: &str, data: &str) -> Result<String, String>;
    /// A function of the module `game`, like "rect". Gives a number and some texts.
    fn game(&mut self, name: &str, a: Game) -> Result<(f64, Vec<String>), String>;
    /// What is on the disk and that the program didn't write itself (that stays in memory).
    /// 'r': the text of a file, 'd': nothing if this folder exists, 'l': the names in a folder.
    fn disk(&mut self, _what: char, _name: &str) -> Option<Vec<String>> {
        None
    }
}
/// Somebody who looks at the program line by line (see src/trace.rs).
pub trait Steps<W> {
    /// Before each line. False: stop the program there.
    fn step(&mut self, run: &Run<W>, at: Pos) -> bool;
}
/// What a function of `game` takes, and the letter of what it gives (see Native).
#[derive(Default)]
pub struct Game {
    pub numbers: Vec<f64>,
    pub texts: Vec<Rc<str>>,
    /// The list that it takes: whole numbers, or the 8 bytes of decimals.
    pub list: Option<Vec<i64>>,
    pub gives: char,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K {
    I,
    F,
    B,
    T,
    L,
    M,
    O,
    N,
}
fn kind(t: &Ty) -> K {
    match t {
        Ty::Int | Ty::Var(_) => K::I,
        Ty::Dec => K::F,
        Ty::Bool => K::B,
        Ty::Text => K::T,
        Ty::List(_) => K::L,
        Ty::Map(..) => K::M,
        Ty::Thing(_) => K::O,
        Ty::Func(_) => K::N,
    }
}
#[derive(Clone)]
pub enum V {
    I(i64),
    F(f64),
    B(bool),
    T(Rc<str>),
    L(Rc<List>),
    M(Rc<Map>),
    O(Rc<Obj>),
    N(Rc<Named>),
}
/// A function that is a value, and the thing that it is in.
pub struct Named {
    f: Fun,
    this: Option<Rc<Obj>>,
}
pub struct List {
    kind: K,
    v: RefCell<Vec<V>>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    I(i64),
    T(Rc<str>),
}
#[derive(Default, Clone)]
struct Items {
    v: Vec<Option<(Key, V)>>,
    place: HashMap<Key, usize>,
}
pub struct Map {
    key: K,
    val: K,
    m: RefCell<Items>,
}
pub struct Obj {
    thing: usize,
    f: RefCell<Vec<V>>,
}

enum Stop {
    /// where, what
    Fail(u32, String),
    Quit,
    NoAnswer,
    Break,
    Continue,
    Return(Option<V>),
}
type R<T> = Result<T, Stop>;
fn bad<T>(line: u32, msg: impl Into<String>) -> R<T> {
    Err(Stop::Fail(line, crate::language::say(&msg.into())))
}
pub enum End {
    Done,
    Quit,
    NoAnswer,
    Fail(u32, String),
}

pub struct Run<'a, W> {
    c: &'a Checker,
    prog: Rc<Program>,
    pub world: W,
    vars: Vec<V>,
    /// the kind of each variable of each function
    kinds: Vec<Vec<K>>,
    fields: Vec<Vec<K>>,
    rng: [u64; 4],
    depth: u32,
    /// How many functions can be running, and the last address of the stack that they can use. A web page
    /// has little room and doesn't say how much; `coli step` goes as far as the real program.
    pub deepest: (u32, usize),
    at_line: u32,
    files: HashMap<String, String>,
    /// real files that the program deleted
    gone: Vec<String>,
    folders: Vec<String>,
    args: Vec<String>,
    /// steps since the output was shown
    out: String,
    pub steps: Option<Box<dyn Steps<W> + 'a>>,
    /// Only with `steps`: the functions that are running, with the line that called each one, and the
    /// names of the variables that have a value.
    calls: Vec<(Here, Pos)>,
    names: RefCell<HashMap<(usize, usize), String>>,
}
#[derive(Clone)]
struct Here {
    inst: usize,
    base: usize,
    this: Option<Rc<Obj>>,
}

pub fn whole(v: f64) -> Option<i64> {
    (v >= -9223372036854775808.0 && v < 9223372036854775808.0 && v as i64 as f64 == v).then_some(v as i64)
}
/// Like printf("%.*g").
fn general(d: f64, digits: usize) -> String {
    let s = format!("{:.*e}", digits - 1, d);
    let (m, e) = s.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    let trim = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };
    if e < -4 || e >= digits as i32 {
        return format!("{}e{}{:02}", trim(m), if e < 0 { '-' } else { '+' }, e.abs());
    }
    trim(&format!("{:.*}", (digits as i32 - 1 - e).max(0) as usize, d))
}
fn show_dec(d: f64) -> String {
    if d.is_nan() {
        "not a number".into()
    } else if d.is_infinite() {
        if d < 0.0 { "-infinity" } else { "infinity" }.into()
    } else if d == d.floor() && d.abs() < 1e15 {
        (d as i64).to_string()
    } else {
        general(d, 15)
    }
}
fn cut(t: &str, n: usize) -> &str {
    let mut n = n.min(t.len());
    while !t.is_char_boundary(n) {
        n -= 1;
    }
    &t[..n]
}
fn parse_number(t: &str) -> Option<f64> {
    let t = t.trim_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c));
    if t.is_empty() || t.len() > 300 || !t.bytes().any(|b| b.is_ascii_digit()) || !t.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}
fn text(s: impl AsRef<str>) -> V {
    V::T(Rc::from(s.as_ref()))
}
fn letters(t: &str) -> usize {
    if t.is_ascii() { t.len() } else { t.chars().count() }
}
fn offset(t: &str, i: usize) -> usize {
    if t.is_ascii() { i.min(t.len()) } else { t.char_indices().nth(i).map_or(t.len(), |x| x.0) }
}
/// "a to b" (b included, negatives from the end) as [a, b)
fn part(a: i64, b: i64, len: usize) -> (usize, usize) {
    let len = len as i64;
    let mut a = if a < 0 { a.wrapping_add(len) } else { a };
    let mut b = if b < 0 { b.wrapping_add(len) } else { b };
    a = a.max(0);
    b = b.min(len - 1) + 1;
    a = a.min(b);
    if b < 0 { (0, 0) } else { (a as usize, b as usize) }
}
fn compare(a: &V, b: &V) -> std::cmp::Ordering {
    match (a, b) {
        (V::T(a), V::T(b)) => a.as_bytes().cmp(b.as_bytes()),
        (V::I(a), V::I(b)) => a.cmp(b),
        (V::B(a), V::B(b)) => a.cmp(b),
        _ => dec(a).partial_cmp(&dec(b)).unwrap_or(std::cmp::Ordering::Equal),
    }
}
/// a <= b. Nothing is true of a decimal that is not a number.
fn at_most(a: &V, b: &V) -> bool {
    !dec(a).is_nan() && !dec(b).is_nan() && compare(a, b).is_le()
}
/// To sort: a decimal that is not a number is always last.
fn order(a: &V, b: &V) -> std::cmp::Ordering {
    let bad = |v: &V| dec(v).is_nan();
    bad(a).cmp(&bad(b)).then_with(|| compare(a, b))
}
fn dec(v: &V) -> f64 {
    match v {
        V::I(i) => *i as f64,
        V::F(f) => *f,
        _ => 0.0,
    }
}
fn int(v: &V) -> i64 {
    if let V::I(i) = v { *i } else { 0 }
}
fn yes(v: &V) -> bool {
    matches!(v, V::B(true))
}
fn t(v: &V) -> Rc<str> {
    if let V::T(t) = v { t.clone() } else { "".into() }
}
fn l(v: &V) -> Rc<List> {
    if let V::L(l) = v { l.clone() } else { unreachable!() }
}
fn same(a: &V, b: &V, depth: u32) -> bool {
    match (a, b) {
        (V::T(a), V::T(b)) => a == b,
        (V::B(a), V::B(b)) => a == b,
        (V::I(a), V::I(b)) => a == b,
        (V::I(_) | V::F(_), V::I(_) | V::F(_)) => dec(a) == dec(b),
        (V::O(a), V::O(b)) => Rc::ptr_eq(a, b),
        (V::N(a), V::N(b)) => a.f == b.f && a.this.as_ref().map(Rc::as_ptr) == b.this.as_ref().map(Rc::as_ptr),
        (V::L(a), V::L(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let (a, b) = (a.v.borrow(), b.v.borrow());
            depth <= 200 && a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| same(x, y, depth + 1))
        }
        (V::M(a), V::M(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let (a, b) = (a.m.borrow(), b.m.borrow());
            depth <= 200
                && a.place.len() == b.place.len()
                && a.v.iter().flatten().all(|(k, v)| b.place.get(k).is_some_and(|i| same(v, &b.v[*i].as_ref().unwrap().1, depth + 1)))
        }
        _ => false,
    }
}
impl V {
    pub fn kind(&self) -> K {
        match self {
            V::I(_) => K::I,
            V::F(_) => K::F,
            V::B(_) => K::B,
            V::T(_) => K::T,
            V::L(_) => K::L,
            V::M(_) => K::M,
            V::O(_) => K::O,
            V::N(_) => K::N,
        }
    }
}
impl List {
    fn new(kind: K, v: Vec<V>) -> V {
        V::L(Rc::new(List { kind, v: RefCell::new(v) }))
    }
}
impl Map {
    fn key(k: &V) -> Key {
        match k {
            V::T(t) => Key::T(t.clone()),
            v => Key::I(int(v)),
        }
    }
    fn get(&self, k: &Key) -> Option<V> {
        let m = self.m.borrow();
        m.place.get(k).map(|i| m.v[*i].as_ref().unwrap().1.clone())
    }
    fn put(&self, k: Key, v: V) {
        let m = &mut *self.m.borrow_mut();
        match m.place.get(&k) {
            Some(&i) => m.v[i].as_mut().unwrap().1 = v,
            None => {
                m.place.insert(k.clone(), m.v.len());
                m.v.push(Some((k, v)));
            }
        }
    }
}
fn unkey(k: &Key) -> V {
    match k {
        Key::I(i) => V::I(*i),
        Key::T(t) => V::T(t.clone()),
    }
}

/// Where a line writes.
enum Place {
    Var(usize, K),
    Field(Rc<Obj>, usize, K),
    Item(Rc<List>, i64),
    Entry(Rc<Map>, Key),
}

impl<'a, W: World> Run<'a, W> {
    pub fn new(c: &'a Checker, world: W, seed: u64, args: Vec<String>) -> Self {
        let mut s = seed;
        let rng = [0; 4].map(|_: u64| {
            s = s.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        });
        Run {
            prog: c.program(),
            kinds: c.insts.iter().map(|i| i.locals.iter().map(|l| kind(&c.ty(&l.ty))).collect()).collect(),
            fields: c.things.iter().map(|t| t.fields.iter().map(|f| kind(&c.ty(&f.1))).collect()).collect(),
            c,
            world,
            vars: vec![],
            rng,
            depth: 0,
            deepest: (5000, 0),
            at_line: 0,
            files: HashMap::new(),
            gone: vec![],
            folders: vec![],
            args,
            out: String::new(),
            steps: None,
            calls: vec![],
            names: Default::default(),
        }
    }
    #[inline(never)]
    pub fn run(&mut self) -> End {
        self.make_room(0);
        let prog = self.prog.clone();
        let r = self.block(&Here { inst: 0, base: 0, this: None }, &prog.main);
        self.flush();
        match r {
            Err(Stop::Fail(line, msg)) => End::Fail(line, msg),
            Err(Stop::Quit) => End::Quit,
            Err(Stop::NoAnswer) => End::NoAnswer,
            _ => End::Done,
        }
    }
    /// For the variables of a function. When somebody looks, those without a value yet can be recognized:
    /// they have the wrong kind.
    fn make_room(&mut self, inst: usize) {
        let looked = self.steps.is_some();
        self.vars.extend(self.kinds[inst].iter().map(|k| if looked && *k == K::I { V::F(0.0) } else { V::I(0) }));
    }
    #[inline(never)]
    fn step(&mut self, at: Pos) -> R<()> {
        if self.prog.included[at.file as usize] {
            return Ok(());
        }
        let mut s = self.steps.take().unwrap();
        let go = s.step(self, at);
        self.steps = Some(s);
        if go { Ok(()) } else { Err(Stop::Quit) }
    }
    pub fn depth(&self) -> usize {
        self.calls.len()
    }
    /// The functions that are running, the oldest first, with the line that called them.
    pub fn calls(&self) -> Vec<(String, Pos)> {
        let name = |h: &Here| match &self.c.insts[h.inst].code {
            Code::Func(f) => h.this.as_ref().map_or(String::new(), |o| self.c.things[o.thing].ast.name.clone() + ".") + &f.name,
            _ => String::new(),
        };
        self.calls.iter().map(|c| (name(&c.0), c.1)).collect()
    }
    /// The variables of the main program (0) or of one of `calls` (1 is the first), with their values.
    pub fn variables(&self, call: usize) -> Vec<(String, V)> {
        let main = Here { inst: 0, base: 0, this: None };
        let h = if call == 0 { &main } else { &self.calls[call - 1].0 };
        let names = self.names.borrow();
        let mut all: Vec<_> = h.this.iter().map(|o| ("self".to_string(), V::O(o.clone()))).collect();
        for (i, k) in self.kinds[h.inst].iter().enumerate() {
            let v = &self.vars[h.base + i];
            let param = || match &self.c.insts[h.inst].code {
                Code::Func(f) => self.c.insts[h.inst].params.iter().position(|p| *p == i).map(|p| f.params[p].name.clone()),
                _ => None,
            };
            // like `ui.letters`: it belongs to a module that comes with Colibri
            let ours = |n: &String| n.split_once('.').is_some_and(|(m, _)| crate::included::find(std::path::Path::new(m)).is_some());
            if let (true, Some(n)) = (v.kind() == *k, names.get(&(h.inst, i)).cloned().or_else(param).filter(|n| !ours(n))) {
                all.push((n, v.clone()));
            }
        }
        all
    }
    /// What is in a list, a map or a thing.
    pub fn inside(&self, v: &V, most: usize) -> Vec<(String, V)> {
        match v {
            V::L(l) => l.v.borrow().iter().take(most).enumerate().map(|(i, x)| (i.to_string(), x.clone())).collect(),
            V::M(m) => m.m.borrow().v.iter().flatten().take(most).map(|(k, x)| (self.brief(&unkey(k), 60), x.clone())).collect(),
            V::O(o) => self.c.things[o.thing].ast.fields.iter().zip(o.f.borrow().iter()).map(|(f, x)| (f.0.clone(), x.clone())).collect(),
            _ => vec![],
        }
    }
    /// The value as a program writes it, but not more than about `most` letters.
    pub fn brief(&self, v: &V, most: usize) -> String {
        let mut s = String::new();
        self.write_brief(&mut s, v, most, 0);
        if s.len() > most + 3 && !s.ends_with("...") {
            s = cut(&s, most).to_string() + "...";
        }
        s
    }
    fn write_brief(&self, s: &mut String, v: &V, most: usize, depth: u32) {
        let (open, close) = match v {
            V::L(_) => ("[".to_string(), "]"),
            V::M(_) => ("{".to_string(), "}"),
            V::O(o) => (self.c.things[o.thing].ast.name.rsplit('.').next().unwrap().to_string() + "(", ")"),
            v => return self.write(s, v, 1),
        };
        *s += &open;
        for (i, (name, x)) in self.inside(v, most / 2 + 1).iter().enumerate() {
            if s.len() > most || depth > 4 {
                *s += "...";
                return;
            }
            *s += if i > 0 { ", " } else { "" };
            match v {
                V::M(_) => *s += &(name.clone() + ": "),
                V::O(_) => *s += &(name.clone() + "="),
                _ => {}
            }
            self.write_brief(s, x, most, depth + 1);
        }
        *s += close;
    }
    fn flush(&mut self) {
        if !self.out.is_empty() {
            self.world.out(&self.out);
            self.out.clear();
        }
    }
    fn show(&mut self, s: &str) {
        self.out += s;
        self.flush(); // the page may stop us at any time
    }
    fn random(&mut self) -> u64 {
        let s = &mut self.rng;
        let r = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        r
    }
    fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return self.random();
        }
        let min = n.wrapping_neg() % n;
        loop {
            let r = self.random();
            if r >= min {
                return r % n;
            }
        }
    }

    // -------------------------------------------------------------- values

    fn ty_of(&self, h: &Here, e: &Expr) -> Ty {
        self.c.ty(&self.c.insts[h.inst].types[&e.id])
    }
    #[inline(never)]
    fn conv(&self, v: V, to: K, line: u32) -> R<V> {
        Ok(match (&v, to) {
            (V::I(i), K::F) => V::F(*i as f64),
            (V::F(f), K::I) => match whole(*f) {
                Some(i) => V::I(i),
                None => return bad(line, format!("a whole number is needed here, but this is {} (you can use round)", show_dec(*f))),
            },
            _ => v,
        })
    }
    #[inline(never)]
    fn coerced(&mut self, h: &Here, e: &Expr, to: K) -> R<V> {
        let v = self.expr(h, e)?;
        self.conv(v, to, e.at.code())
    }
    fn int(&mut self, h: &Here, e: &Expr) -> R<i64> {
        Ok(int(&self.coerced(h, e, K::I)?))
    }
    fn dec(&mut self, h: &Here, e: &Expr) -> R<f64> {
        Ok(dec(&self.expr(h, e)?))
    }
    fn txt(&mut self, h: &Here, e: &Expr) -> R<Rc<str>> {
        let v = self.expr(h, e)?;
        Ok(self.to_text(&v))
    }
    pub fn to_text(&self, v: &V) -> Rc<str> {
        match v {
            V::T(t) => t.clone(),
            v => {
                let mut s = String::new();
                self.write(&mut s, v, 0);
                s.into()
            }
        }
    }
    fn write(&self, s: &mut String, v: &V, depth: u32) {
        if depth > 8 && matches!(v, V::L(_) | V::M(_) | V::O(_)) {
            *s += "...";
            return;
        }
        match v {
            V::I(i) => *s += &i.to_string(),
            V::F(f) => *s += &show_dec(*f),
            V::B(b) => *s += if *b { "true" } else { "false" },
            V::T(t) if depth > 0 => {
                s.push('"');
                *s += t;
                s.push('"');
            }
            V::T(t) => *s += t,
            V::L(l) => {
                s.push('[');
                for (i, x) in l.v.borrow().iter().enumerate() {
                    if i > 0 {
                        *s += ", ";
                    }
                    self.write(s, x, depth + 1);
                }
                s.push(']');
            }
            V::M(m) => {
                s.push('{');
                for (i, (k, x)) in m.m.borrow().v.iter().flatten().enumerate() {
                    if i > 0 {
                        *s += ", ";
                    }
                    self.write(s, &unkey(k), depth + 1);
                    *s += ": ";
                    self.write(s, x, depth + 1);
                }
                s.push('}');
            }
            V::O(o) => {
                let ast = &self.c.things[o.thing].ast;
                *s += ast.name.rsplit('.').next().unwrap();
                s.push('(');
                for (i, x) in o.f.borrow().iter().enumerate() {
                    if i > 0 {
                        *s += ", ";
                    }
                    *s += &ast.fields[i].0;
                    s.push('=');
                    self.write(s, x, depth + 1);
                }
                s.push(')');
            }
            V::N(f) => *s += f.f.name.rsplit('.').next().unwrap(),
        }
    }
    fn json(&self, s: &mut String, v: &V, depth: u32, line: u32) -> R<()> {
        if depth > 500 {
            return bad(line, "this value contains itself, it can't become JSON");
        }
        match v {
            V::I(_) | V::B(_) => self.write(s, v, 0),
            V::F(f) if !f.is_finite() => *s += "null",
            V::F(f) if *f == f.floor() && f.abs() < 1e15 => *s += &show_dec(*f),
            V::F(f) => {
                *s += &(15..18).map(|n| general(*f, n)).find(|t| t.parse() == Ok(*f)).unwrap();
            }
            V::T(t) => {
                s.push('"');
                for c in t.chars() {
                    match c {
                        '\n' => *s += "\\n",
                        '\t' => *s += "\\t",
                        '\r' => *s += "\\r",
                        '"' | '\\' => {
                            s.push('\\');
                            s.push(c);
                        }
                        c if c < ' ' => *s += &format!("\\u{:04x}", c as u32),
                        c => s.push(c),
                    }
                }
                s.push('"');
            }
            V::L(l) => {
                s.push('[');
                for (i, x) in l.v.borrow().iter().enumerate() {
                    if i > 0 {
                        *s += ", ";
                    }
                    self.json(s, x, depth + 1, line)?;
                }
                s.push(']');
            }
            V::M(m) => {
                s.push('{');
                for (i, (k, x)) in m.m.borrow().v.iter().flatten().enumerate() {
                    if i > 0 {
                        *s += ", ";
                    }
                    self.json(s, &V::T(self.to_text(&unkey(k))), depth + 1, line)?;
                    *s += ": ";
                    self.json(s, x, depth + 1, line)?;
                }
                s.push('}');
            }
            V::O(o) => {
                s.push('{');
                for (i, x) in o.f.borrow().iter().enumerate() {
                    if i > 0 {
                        *s += ", ";
                    }
                    *s += &format!("\"{}\": ", self.c.things[o.thing].ast.fields[i].0);
                    self.json(s, x, depth + 1, line)?;
                }
                s.push('}');
            }
            V::N(_) => unreachable!(),
        }
        Ok(())
    }

    // -------------------------------------------------------------- places

    #[inline(never)]
    fn slot(&self, h: &Here, id: u32, name: &str) -> Place {
        let var = self.c.insts[h.inst].vars[&id];
        if self.steps.is_some() {
            match var {
                VarRef::Local(i) => drop(self.names.borrow_mut().entry((h.inst, i)).or_insert_with(|| name.into())),
                VarRef::Global(i) => drop(self.names.borrow_mut().entry((0, i)).or_insert_with(|| name.into())),
                VarRef::Field => {}
            }
        }
        match var {
            VarRef::Local(i) => Place::Var(h.base + i, self.kinds[h.inst][i]),
            VarRef::Global(i) => Place::Var(i, self.kinds[0][i]),
            VarRef::Field => {
                let o = h.this.clone().unwrap();
                let i = self.c.things[o.thing].fields.iter().position(|f| f.0 == name).unwrap();
                let k = self.fields[o.thing][i];
                Place::Field(o, i, k)
            }
        }
    }
    #[inline(never)]
    fn place(&mut self, h: &Here, e: &Expr) -> R<Place> {
        Ok(match &e.kind {
            Kind::Name(n) => self.slot(h, e.id, n),
            Kind::Field(o, n) => {
                let V::O(o) = self.expr(h, o)? else { unreachable!() };
                let i = self.c.things[o.thing].fields.iter().position(|f| f.0 == *n).unwrap();
                let k = self.fields[o.thing][i];
                Place::Field(o, i, k)
            }
            Kind::Index(o, i) => match self.expr(h, o)? {
                V::L(l) => Place::Item(l, self.int(h, i)?),
                V::M(m) => {
                    let k = self.coerced(h, i, m.key)?;
                    Place::Entry(m, Map::key(&k))
                }
                _ => unreachable!(),
            },
            _ => unreachable!(),
        })
    }
    #[inline(never)]
    fn load(&self, p: &Place, line: u32) -> R<V> {
        Ok(match p {
            Place::Var(i, _) => self.vars[*i].clone(),
            Place::Field(o, i, _) => o.f.borrow()[*i].clone(),
            Place::Item(l, i) => {
                let l = l.v.borrow();
                l[self.index(*i, l.len(), line, "list", "item")?].clone()
            }
            Place::Entry(m, k) => match m.get(k) {
                Some(v) => v,
                None => {
                    let what = match k {
                        Key::T(t) => format!("\"{}\"", cut(t, 60)),
                        Key::I(i) => i.to_string(),
                    };
                    return bad(line, format!("{what} is not in this map (check with `in`, or use get)"));
                }
            },
        })
    }
    #[inline(never)]
    fn store(&mut self, p: &Place, v: V, line: u32) -> R<()> {
        match p {
            Place::Var(i, k) => self.vars[*i] = self.conv(v, *k, line)?,
            Place::Field(o, i, k) => o.f.borrow_mut()[*i] = self.conv(v, *k, line)?,
            Place::Item(l, i) => {
                let v = self.conv(v, l.kind, line)?;
                let mut l = l.v.borrow_mut();
                let i = self.index(*i, l.len(), line, "list", "item")?;
                l[i] = v;
            }
            Place::Entry(m, k) => m.put(k.clone(), self.conv(v, m.val, line)?),
        }
        Ok(())
    }
    fn index(&self, i: i64, len: usize, line: u32, what: &str, item: &str) -> R<usize> {
        let n = len as i64;
        if i >= 0 && i < n {
            Ok(i as usize)
        } else if i < 0 && i >= -n {
            Ok((i + n) as usize)
        } else if n == 0 {
            bad(line, format!("this {what} is empty, so there is no {item} number {i}"))
        } else {
            bad(line, format!("there is no {item} number {i}: this {what} has {n} (numbers go from 0 to {})", n - 1))
        }
    }

    // -------------------------------------------------------------- lines

    #[inline(never)]
    fn block(&mut self, h: &Here, b: &[Stmt]) -> R<()> {
        for s in b {
            if self.steps.is_some() {
                self.step(s.at)?;
            }
            match &s.kind {
                Do::Return(Some(e)) => {
                    let v = self.any(h, e)?.expect("a value");
                    return self.leave(h, v, e.at.code());
                }
                Do::If(c, a, b) => {
                    let c = self.any(h, c)?;
                    self.block(h, if matches!(c, Some(V::B(true))) { a } else { b })?;
                }
                Do::Expr(e) => {
                    self.any(h, e)?;
                }
                _ => self.stmt(h, s)?,
            }
        }
        Ok(())
    }
    #[inline(never)]
    fn leave(&mut self, h: &Here, v: V, line: u32) -> R<()> {
        let k = kind(&self.c.ty(self.c.insts[h.inst].ret.as_ref().unwrap()));
        Err(Stop::Return(Some(self.conv(v, k, line)?)))
    }
    /// One turn of a loop: false to stop it.
    fn turn(&mut self, h: &Here, b: &[Stmt], at: Pos) -> R<bool> {
        match self.block(h, b) {
            Err(Stop::Break) => return Ok(false),
            Err(Stop::Continue) | Ok(()) => {}
            Err(e) => return Err(e),
        }
        if self.steps.is_some() {
            self.step(at)?; // back to the first line of the loop
        }
        Ok(true)
    }
    #[inline(never)]
    fn stmt(&mut self, h: &Here, s: &Stmt) -> R<()> {
        let line = s.at.code();
        match &s.kind {
            Do::Expr(_) | Do::If(..) | Do::Return(Some(_)) => unreachable!(), // see block
            Do::Assign(l, r) if l.len() == 1 => {
                let v = self.expr(h, &r[0])?;
                let p = self.place(h, &l[0])?;
                self.store(&p, v, line)?;
            }
            Do::Assign(l, r) => {
                let vals = r.iter().map(|e| self.expr(h, e)).collect::<R<Vec<V>>>()?;
                for (e, v) in l.iter().zip(vals) {
                    let p = self.place(h, e)?;
                    self.store(&p, v, line)?;
                }
            }
            Do::Change(e, op, r) => {
                let p = self.place(h, e)?;
                let v = self.expr(h, r)?;
                let old = self.load(&p, line)?;
                let new = self.math(*op, old, v, line)?;
                self.store(&p, new, line)?;
            }
            Do::Match(what, cases, other) => {
                let x = self.expr(h, what)?;
                for c in cases {
                    for v in &c.values {
                        let fits = if let Kind::Range(a, z, _) = &v.kind {
                            let (a, z) = (self.expr(h, a)?, self.expr(h, z)?);
                            at_most(&a, &x) && at_most(&x, &z)
                        } else {
                            same(&x, &self.expr(h, v)?, 0)
                        };
                        if fits {
                            return self.block(h, &c.body);
                        }
                    }
                }
                if let Some(b) = other {
                    self.block(h, b)?;
                }
            }
            Do::While(c, b) => {
                while yes(&self.expr(h, c)?) {
                    if !self.turn(h, b, s.at)? {
                        break;
                    }
                }
            }
            Do::Repeat(None, b) => while self.turn(h, b, s.at)? {},
            Do::Repeat(Some(n), b) => {
                for _ in 0..self.int(h, n)? {
                    if !self.turn(h, b, s.at)? {
                        break;
                    }
                }
            }
            Do::For(names, e, b) => self.each(h, names, e, &mut |r| r.turn(h, b, s.at))?,
            Do::Return(None) => return Err(Stop::Return(None)),
            Do::Break => return Err(Stop::Break),
            Do::Continue => return Err(Stop::Continue),
            Do::Global(_) | Do::Pass => {}
            Do::Try(a, name, b) => {
                let (size, depth) = (self.vars.len(), self.depth);
                match self.block(h, a) {
                    Err(Stop::Fail(_, msg)) => {
                        self.vars.truncate(size);
                        self.depth = depth;
                        if let Some((n, id)) = name {
                            let p = self.slot(h, *id, n);
                            self.store(&p, text(cut(&msg, 1023)), line)?;
                        }
                        self.block(h, b)?;
                    }
                    r => r?,
                }
            }
        }
        Ok(())
    }
    #[inline(never)]
    fn each(&mut self, h: &Here, names: &[(String, u32)], e: &Expr, turn: &mut dyn FnMut(&mut Self) -> R<bool>) -> R<()> {
        let line = e.at.code();
        let set = |r: &mut Self, i: usize, v: V| {
            let p = r.slot(h, names[i].1, &names[i].0);
            r.store(&p, v, line)
        };
        let last = names.len() - 1;
        if let Kind::Range(a, z, step) = &e.kind {
            if step.as_ref().is_some_and(|s| self.ty_of(h, s) == Ty::Dec) {
                let (a, z, s) = (self.dec(h, a)?, self.dec(h, z)?, self.dec(h, step.as_ref().unwrap())?);
                if s == 0.0 {
                    return bad(line, "step can't be zero");
                }
                let n = ((z - a) / s + 1e-9).floor();
                let mut k = 0i64;
                while k as f64 <= n {
                    set(self, 0, V::F(a + k as f64 * s))?;
                    if !turn(self)? {
                        break;
                    }
                    k += 1;
                }
                return Ok(());
            }
            let (mut k, z) = (self.int(h, a)?, self.int(h, z)?);
            if step.is_none() && z == i64::MAX {
                return bad(line, BIG);
            }
            let s = step.as_ref().map_or(Ok(1), |s| self.int(h, s))?;
            if s == 0 {
                return bad(line, "step can't be zero");
            }
            while if s > 0 { k <= z } else { k >= z } {
                set(self, 0, V::I(k))?;
                if !turn(self)? {
                    break;
                }
                match k.checked_add(s) {
                    Some(n) => k = n,
                    None => break,
                }
            }
            return Ok(());
        }
        match self.expr(h, e)? {
            V::L(l) => {
                let n = l.v.borrow().len();
                for i in 0..n {
                    let Some(v) = l.v.borrow().get(i).cloned() else { break };
                    if last == 1 {
                        set(self, 0, V::I(i as i64))?;
                    }
                    set(self, last, v)?;
                    if !turn(self)? {
                        break;
                    }
                }
            }
            V::T(t) => {
                for (i, c) in t.chars().enumerate() {
                    if last == 1 {
                        set(self, 0, V::I(i as i64))?;
                    }
                    set(self, last, text(c.encode_utf8(&mut [0; 4])))?;
                    if !turn(self)? {
                        break;
                    }
                }
            }
            V::M(m) => {
                let n = m.m.borrow().v.len();
                for i in 0..n {
                    let Some(item) = m.m.borrow().v.get(i).cloned() else { break };
                    let Some((k, v)) = item else { continue };
                    set(self, 0, unkey(&k))?;
                    if last == 1 {
                        set(self, 1, v)?;
                    }
                    if !turn(self)? {
                        break;
                    }
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    // -------------------------------------------------------------- expressions

    #[inline(never)]
    fn math(&mut self, op: Op, a: V, b: V, line: u32) -> R<V> {
        const ZERO: &str = "can't divide by zero";
        let big = |v: Option<i64>| v.map_or_else(|| bad(line, BIG), |v| Ok(V::I(v)));
        Ok(match (op, &a, &b) {
            (Op::Add, V::T(_), _) | (Op::Add, _, V::T(_)) => {
                let (x, y) = (self.to_text(&a), self.to_text(&b));
                let mut s = String::with_capacity(x.len() + y.len());
                s += &x;
                s += &y;
                text(s)
            }
            (Op::Add, V::L(x), V::L(y)) => List::new(x.kind, [x.v.borrow().as_slice(), y.v.borrow().as_slice()].concat()),
            (Op::Mul, V::T(_) | V::L(_), _) => {
                let n = int(&self.conv(b, K::I, line)?).max(0) as usize;
                let size = if let V::L(l) = &a { l.v.borrow().len() } else { t(&a).len() };
                if size.saturating_mul(n) > 200_000_000 {
                    return bad(0, "the computer has no more memory for this program");
                }
                match &a {
                    V::T(s) => text(s.repeat(n)),
                    _ => {
                        let l = l(&a);
                        let v = l.v.borrow();
                        List::new(l.kind, v.iter().cycle().take(v.len() * n).cloned().collect())
                    }
                }
            }
            (Op::Div, ..) => {
                if dec(&b) == 0.0 {
                    return bad(line, ZERO);
                }
                V::F(dec(&a) / dec(&b))
            }
            (_, &V::I(x), &V::I(y)) => match op {
                Op::Add => big(x.checked_add(y))?,
                Op::Sub => big(x.checked_sub(y))?,
                Op::Mul => big(x.checked_mul(y))?,
                Op::IDiv | Op::Mod if y == 0 => return bad(line, ZERO),
                Op::IDiv if y == -1 => big(x.checked_neg())?,
                Op::IDiv => V::I(x.div_euclid(y) - (y < 0 && x.rem_euclid(y) != 0) as i64),
                Op::Mod if y == -1 => V::I(0),
                Op::Mod => {
                    let r = x % y;
                    V::I(if r != 0 && (r < 0) != (y < 0) { r + y } else { r })
                }
                _ => {
                    if y < 0 {
                        return bad(line, "a whole number can't have a negative power; write it with a decimal, like 2.0 ** -1");
                    }
                    let (mut r, mut a, mut n) = (1i64, x, y);
                    loop {
                        if n & 1 == 1 {
                            r = int(&big(r.checked_mul(a))?);
                        }
                        n >>= 1;
                        if n == 0 {
                            break V::I(r);
                        }
                        a = int(&big(a.checked_mul(a))?);
                    }
                }
            },
            _ => {
                let (x, y) = (dec(&a), dec(&b));
                V::F(match op {
                    Op::Add => x + y,
                    Op::Sub => x - y,
                    Op::Mul => x * y,
                    Op::IDiv | Op::Mod if y == 0.0 => return bad(line, ZERO),
                    Op::IDiv => (x / y).floor(),
                    Op::Mod => {
                        let r = x % y;
                        if r != 0.0 && (r < 0.0) != (y < 0.0) { r + y } else { r }
                    }
                    _ if y == 2.0 => x * x,
                    _ => x.powf(y),
                })
            }
        })
    }
    fn expr(&mut self, h: &Here, e: &Expr) -> R<V> {
        Ok(self.any(h, e)?.expect("a value"))
    }
    #[inline(never)]
    fn collect(&mut self, h: &Here, e: &Expr) -> R<V> {
        let Kind::Each(value, names, list, test) = &e.kind else { unreachable!() };
        let Ty::List(x) = self.ty_of(h, e) else { unreachable!() };
        let (k, out) = (kind(&x), Cell::new(vec![]));
        self.each(h, names, list, &mut |r| {
            if let Some(t) = test {
                if !yes(&r.expr(h, t)?) {
                    return Ok(true);
                }
            }
            let v = r.coerced(h, value, k)?;
            let mut o = out.take();
            o.push(v);
            out.set(o);
            Ok(true)
        })?;
        Ok(List::new(k, out.take()))
    }
    /// A web page gives little room to functions that call themselves: what they use the most
    /// is here, in small functions, and the rest is apart.
    #[inline(never)]
    fn any(&mut self, h: &Here, e: &Expr) -> R<Option<V>> {
        match &e.kind {
            Kind::Bin(op, a, b) if !matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) => self.calc(h, e, *op, a, b),
            Kind::Call(n, a) => match self.user_func(h, e) {
                Some(i) => self.call_inst(h, i, if self.c.insts[i].thing.is_some() { h.this.clone() } else { None }, n, a, e),
                None => self.call(h, e, n, a),
            },
            Kind::Method(o, n, a) => {
                let v = self.any(h, o)?;
                self.on(h, e, v, n, a)
            }
            Kind::CallIt(f, a) => {
                let f = self.any(h, f)?;
                self.call_value(h, e, f, a)
            }
            _ => self.other(h, e),
        }
    }
    #[inline(never)]
    fn on(&mut self, h: &Here, e: &Expr, v: Option<V>, n: &str, a: &Args) -> R<Option<V>> {
        match (self.user_func(h, e), v) {
            (Some(i), Some(V::O(o))) => self.call_inst(h, i, Some(o), n, a, e),
            (None, Some(V::O(o))) => {
                let i = self.c.things[o.thing].fields.iter().position(|f| f.0 == *n).unwrap();
                let f = o.f.borrow()[i].clone();
                self.call_value(h, e, Some(f), a)
            }
            (_, v) => self.method(h, e, v.expect("a value"), n, a),
        }
    }
    #[inline(never)]
    fn call_value(&mut self, h: &Here, e: &Expr, f: Option<V>, a: &Args) -> R<Option<V>> {
        let Some(V::N(f)) = f else { unreachable!() };
        let i = self.chosen(h, e, &f);
        let v = self.call_inst(h, i, f.this.clone(), &f.f.name, a, e)?;
        self.result(h, e, v)
    }
    fn chosen(&self, h: &Here, e: &Expr, f: &Named) -> usize {
        self.c.insts[h.inst].values[&e.id].iter().find(|x| x.0 == f.f).unwrap().1
    }
    /// All the functions that can be there give the same kind.
    fn result(&self, h: &Here, e: &Expr, v: Option<V>) -> R<Option<V>> {
        match (v, self.c.insts[h.inst].types.get(&e.id)) {
            (Some(v), Some(t)) => self.conv(v, kind(&self.c.ty(t)), e.at.code()).map(Some),
            _ => Ok(None),
        }
    }
    #[inline(never)]
    fn user_func(&self, h: &Here, e: &Expr) -> Option<usize> {
        self.c.insts[h.inst].calls.get(&e.id).copied().filter(|i| matches!(self.c.insts[*i].code, Code::Func(_)))
    }
    #[inline(never)]
    fn calc(&mut self, h: &Here, e: &Expr, op: Op, a: &Expr, b: &Expr) -> R<Option<V>> {
        let x = self.any(h, a)?.expect("a value");
        let y = self.any(h, b)?.expect("a value");
        self.math(op, x, y, e.at.code()).map(Some)
    }
    #[inline(never)]
    fn other(&mut self, h: &Here, e: &Expr) -> R<Option<V>> {
        let line = e.at.code();
        Ok(Some(match &e.kind {
            Kind::Int(v) => V::I(*v),
            Kind::Dec(v) => V::F(*v),
            Kind::Bool(v) => V::B(*v),
            Kind::Text(s) => text(s),
            Kind::Interp(parts) => {
                let mut s = String::new();
                for p in parts {
                    s += &self.txt(h, p)?;
                }
                text(s)
            }
            Kind::Name(n) if !self.c.insts[h.inst].vars.contains_key(&e.id) => {
                if let Ty::Func(f) = self.ty_of(h, e) {
                    let this = h.this.clone().filter(|_| f[0].thing.is_some());
                    return Ok(Some(V::N(Rc::new(Named { f: f[0].clone(), this }))));
                }
                debug_assert_eq!(n, "pi");
                V::F(std::f64::consts::PI)
            }
            Kind::Name(n) => self.load(&self.slot(h, e.id, n), line)?,
            Kind::SelfRef => V::O(h.this.clone().unwrap()),
            Kind::List(items) => {
                let Ty::List(x) = self.ty_of(h, e) else { unreachable!() };
                let k = kind(&x);
                let v = items.iter().map(|i| self.coerced(h, i, k)).collect::<R<_>>()?;
                List::new(k, v)
            }
            Kind::Each(..) => self.collect(h, e)?,
            Kind::Parallel(e) => self.collect(h, e)?, // one after the other here
            Kind::Pick(test, a, b) => {
                let k = kind(&self.ty_of(h, e));
                let c = self.expr(h, test)?;
                self.coerced(h, if yes(&c) { a } else { b }, k)?
            }
            Kind::Map(items) => {
                let Ty::Map(k, v) = self.ty_of(h, e) else { unreachable!() };
                let m = Map { key: kind(&k), val: kind(&v), m: Default::default() };
                for (a, b) in items {
                    let a = self.coerced(h, a, m.key)?;
                    let b = self.coerced(h, b, m.val)?;
                    m.put(Map::key(&a), b);
                }
                V::M(Rc::new(m))
            }
            Kind::Neg(a) => match self.expr(h, a)? {
                V::F(f) => V::F(-f),
                v => self.math(Op::Sub, V::I(0), v, line)?,
            },
            Kind::Not(a) => V::B(!yes(&self.expr(h, a)?)),
            Kind::And(a, b) => V::B(yes(&self.expr(h, a)?) && yes(&self.expr(h, b)?)),
            Kind::Or(a, b) => V::B(yes(&self.expr(h, a)?) || yes(&self.expr(h, b)?)),
            Kind::In(a, b) => {
                let x = self.expr(h, a)?;
                if let Kind::Range(p, q, _) = &b.kind {
                    let (p, q) = (self.expr(h, p)?, self.expr(h, q)?);
                    return Ok(Some(V::B(at_most(&p, &x) && at_most(&x, &q))));
                }
                V::B(match self.expr(h, b)? {
                    V::T(s) => s.contains(&*t(&x)),
                    V::L(l) => {
                        let x = self.conv(x, l.kind, line)?;
                        let v = l.v.borrow();
                        v.iter().any(|y| same(y, &x, 0))
                    }
                    V::M(m) => {
                        let x = self.conv(x, m.key, line)?;
                        m.get(&Map::key(&x)).is_some()
                    }
                    _ => unreachable!(),
                })
            }
            Kind::Bin(op, a, b) => {
                let x = self.expr(h, a)?;
                let y = self.expr(h, b)?;
                let numbers = matches!((&x, &y), (V::I(_) | V::F(_), V::I(_) | V::F(_)));
                V::B(match op {
                    Op::Eq => same(&x, &y, 0),
                    Op::Ne => !same(&x, &y, 0),
                    Op::Lt | Op::Le | Op::Gt | Op::Ge if numbers && (matches!(x, V::F(_)) || matches!(y, V::F(_))) => {
                        let (x, y) = (dec(&x), dec(&y));
                        match op {
                            Op::Lt => x < y,
                            Op::Le => x <= y,
                            Op::Gt => x > y,
                            _ => x >= y,
                        }
                    }
                    Op::Lt => compare(&x, &y).is_lt(),
                    Op::Le => at_most(&x, &y),
                    Op::Gt => compare(&x, &y).is_gt(),
                    Op::Ge => at_most(&y, &x),
                    _ => unreachable!(),
                })
            }
            Kind::Range(a, b, step) => {
                let Ty::List(x) = self.ty_of(h, e) else { unreachable!() };
                let (mut a, b) = (self.int(h, a)?, self.int(h, b)?);
                let s = step.as_ref().map_or(Ok(1), |s| self.int(h, s))?;
                if s == 0 {
                    return bad(line, "step can't be zero");
                }
                let mut v = vec![];
                while if s > 0 { a <= b } else { a >= b } {
                    v.push(self.conv(V::I(a), kind(&x), line)?);
                    match a.checked_add(s) {
                        Some(n) => a = n,
                        None => break,
                    }
                    if v.len() > 50_000_000 {
                        return bad(0, "the computer has no more memory for this program");
                    }
                }
                List::new(kind(&x), v)
            }
            Kind::Index(o, i) => {
                let v = self.expr(h, o)?;
                if let Kind::Range(a, b, _) = &i.kind {
                    let (a, b) = (self.int(h, a)?, self.int(h, b)?);
                    return Ok(Some(match &v {
                        V::T(s) => {
                            let (a, b) = part(a, b, letters(s));
                            text(&s[offset(s, a)..offset(s, b)])
                        }
                        v => {
                            let l = l(v);
                            let v = l.v.borrow();
                            let (a, b) = part(a, b, v.len());
                            List::new(l.kind, v[a..b].to_vec())
                        }
                    }));
                }
                match v {
                    V::T(s) => {
                        let i = self.int(h, i)?;
                        let i = self.index(i, letters(&s), line, "text", "letter")?;
                        let from = offset(&s, i);
                        let n = s[from..].chars().next().unwrap().len_utf8();
                        text(&s[from..from + n])
                    }
                    V::L(l) => {
                        let i = self.int(h, i)?;
                        self.load(&Place::Item(l, i), line)?
                    }
                    V::M(m) => {
                        let k = self.coerced(h, i, m.key)?;
                        self.load(&Place::Entry(m, Map::key(&k)), line)?
                    }
                    _ => unreachable!(),
                }
            }
            Kind::Field(o, n) => match self.expr(h, o)? {
                V::O(o) => match self.c.things[o.thing].fields.iter().position(|f| f.0 == *n) {
                    Some(i) => {
                        let v = o.f.borrow()[i].clone();
                        v
                    }
                    None => V::N(Rc::new(Named { f: Fun { thing: Some(o.thing), name: n.clone() }, this: Some(o) })),
                },
                v => self.length(&v),
            },
            Kind::Call(..) | Kind::Method(..) | Kind::CallIt(..) => unreachable!(),
        }))
    }
    fn length(&self, v: &V) -> V {
        V::I(match v {
            V::T(t) => letters(t),
            V::L(l) => l.v.borrow().len(),
            V::M(m) => m.m.borrow().place.len(),
            _ => 0,
        } as i64)
    }

    #[inline(never)]
    fn call_inst(&mut self, h: &Here, i: usize, this: Option<Rc<Obj>>, n: &str, a: &Args, e: &Expr) -> R<Option<V>> {
        let args = self.values(h, i, n, a, e)?;
        let Code::Func(f) = &self.c.insts[i].code else { unreachable!() };
        let base = self.enter(i, f, args, e)?;
        let inside = Here { inst: i, base, this };
        self.follow(&inside, e.at);
        let r = self.block(&inside, &f.body);
        self.after(base, r)
    }
    /// For `steps`: this function starts.
    fn follow(&mut self, h: &Here, at: Pos) {
        if self.steps.is_some() {
            self.calls.push((h.clone(), at));
        }
    }
    #[inline(never)]
    fn after(&mut self, base: usize, r: R<()>) -> R<Option<V>> {
        self.vars.truncate(base);
        self.depth -= 1;
        self.calls.truncate(self.depth as usize); // their variables are gone: nobody can look at them any more
        match r {
            Err(Stop::Return(v)) => Ok(v),
            Ok(()) => Ok(None),
            Err(e) => Err(e),
        }
    }
    #[inline(never)]
    fn values(&mut self, h: &Here, i: usize, n: &str, a: &Args, e: &Expr) -> R<Vec<Option<V>>> {
        let c = self.c;
        let inst = &c.insts[i];
        let Code::Func(f) = &inst.code else { unreachable!() };
        let names: Vec<(&str, bool)> = f.params.iter().map(|p| (p.name.as_str(), p.default.is_some())).collect();
        let vals = match_args(n, &names, a, e.at).unwrap_or_else(|_| unreachable!());
        let types: Vec<Ty> = inst.args.iter().map(|a| c.ty(a)).collect();
        let mut args: Vec<Option<V>> = vec![None; types.len()];
        for x in a.list.iter().chain(a.named.iter().map(|x| &x.1)) {
            let k = vals.iter().position(|v| v.is_some_and(|v| v.id == x.id)).unwrap();
            args[k] = Some(self.coerced(h, x, kind(&types[k]))?);
        }
        self.others(h, i, &mut args)?;
        Ok(args)
    }
    /// The values that a call doesn't give.
    #[inline(never)]
    fn others(&mut self, h: &Here, i: usize, args: &mut [Option<V>]) -> R<()> {
        let c = self.c;
        let Code::Func(f) = &c.insts[i].code else { unreachable!() };
        for (k, v) in args.iter_mut().enumerate().filter(|x| x.1.is_none()) {
            *v = Some(match &c.ty(&c.insts[i].args[k]) {
                Ty::List(x) => List::new(kind(x), vec![]),
                Ty::Map(a, b) => V::M(Rc::new(Map { key: kind(a), val: kind(b), m: Default::default() })),
                t => self.coerced(h, f.params[k].default.as_ref().unwrap(), kind(t))?,
            });
        }
        Ok(())
    }
    /// Sorts a list with what a function gives for each item.
    #[inline(never)]
    fn sort_with(&mut self, h: &Here, e: &Expr, l: &List, f: &Named) -> R<()> {
        let i = self.chosen(h, e, f);
        let Code::Func(code) = &self.c.insts[i].code else { unreachable!() };
        let mut keys = vec![];
        let n = l.v.borrow().len(); // the function can add some
        while let Some(item) = { let v = l.v.borrow().get(keys.len()).filter(|_| keys.len() < n).cloned(); v } {
            let mut args = vec![None; code.params.len()];
            args[0] = Some(item);
            self.others(h, i, &mut args)?;
            let base = self.enter(i, code, args, e)?;
            let inside = Here { inst: i, base, this: f.this.clone() };
            self.follow(&inside, e.at);
            let r = self.block(&inside, &code.body);
            let key = self.after(base, r)?;
            keys.push(self.result(h, e, key)?.expect("a value"));
        }
        let mut v = l.v.borrow_mut();
        if v.len() != keys.len() {
            return bad(e.at.code(), "this list changed while it was being sorted");
        }
        let mut both: Vec<(V, V)> = keys.into_iter().zip(v.drain(..)).collect();
        both.sort_by(|a, b| order(&a.0, &b.0));
        v.extend(both.into_iter().map(|x| x.1));
        Ok(())
    }
    #[inline(never)]
    fn enter(&mut self, i: usize, f: &Func, args: Vec<Option<V>>, e: &Expr) -> R<usize> {
        let inside = |at: Pos| self.prog.included[at.file as usize];
        if inside(f.at) && !inside(e.at) {
            self.at_line = e.at.code();
        }
        let here = 0u8;
        if self.depth >= self.deepest.0 || (&raw const here as usize) < self.deepest.1 {
            return bad(f.at.code(), "a function calls itself too many times without stopping");
        }
        let base = self.vars.len();
        self.make_room(i);
        for (p, v) in self.c.insts[i].params.iter().zip(args) {
            self.vars[base + p] = self.conv(v.unwrap(), self.kinds[i][*p], 0)?;
        }
        self.depth += 1; // the last: `after` takes it away, and only for a function that started
        Ok(base)
    }
    fn new_thing(&mut self, i: usize) -> R<Rc<Obj>> {
        let c = self.c;
        let thing = c.insts[i].thing.unwrap();
        let ast = c.things[thing].ast.clone();
        let here = Here { inst: i, base: self.vars.len(), this: None };
        self.vars.resize(here.base + self.kinds[i].len(), V::I(0));
        let mut f = vec![];
        for (k, (_, _, e)) in ast.fields.iter().enumerate() {
            f.push(self.coerced(&here, e, self.fields[thing][k])?);
        }
        self.vars.truncate(here.base);
        Ok(Rc::new(Obj { thing, f: RefCell::new(f) }))
    }

    #[inline(never)]
    fn call(&mut self, h: &Here, e: &Expr, n: &str, a: &Args) -> R<Option<V>> {
        let line = e.at.code();
        let c = self.c;
        if let Some(&i) = c.insts[h.inst].calls.get(&e.id) {
            let thing = c.insts[i].thing.unwrap();
            let names: Vec<(&str, bool)> = c.things[thing].fields.iter().map(|f| (f.0.as_str(), true)).collect();
            let vals = match_args(n, &names, a, e.at).unwrap_or_else(|_| unreachable!());
            let mut sets = vec![];
            for x in a.list.iter().chain(a.named.iter().map(|x| &x.1)) {
                let k = vals.iter().position(|v| v.is_some_and(|v| v.id == x.id)).unwrap();
                sets.push((k, self.coerced(h, x, self.fields[thing][k])?));
            }
            let o = self.new_thing(i)?;
            for (k, v) in sets {
                o.f.borrow_mut()[k] = v;
            }
            return Ok(Some(V::O(o)));
        }
        if c.insts[h.inst].values.contains_key(&e.id) {
            let f = self.load(&self.slot(h, e.id, n), line)?;
            return self.call_value(h, e, Some(f), a);
        }
        if n == "print" || n == "write" {
            // everything is computed first, then shown
            let mut shown = vec![];
            for (i, x) in a.list.iter().enumerate() {
                if i > 0 {
                    shown.push(text(" "));
                }
                let parts = if let Kind::Interp(p) = &x.kind { p.as_slice() } else { std::slice::from_ref(x) };
                for p in parts {
                    shown.push(self.expr(h, p)?);
                }
            }
            let mut s: String = shown.iter().map(|v| self.to_text(v).to_string()).collect();
            if n == "print" {
                s.push('\n');
            }
            self.show(&s);
            return Ok(None);
        }
        if let Some(r) = self.native(h, n, a, line) {
            return r;
        }
        let x = a.list.first();
        let long = |t: &str| cut(t, 200).to_string();
        Ok(Some(match n {
            "ask" => {
                if let Some(x) = x {
                    let q = self.txt(h, x)?;
                    self.show(&q);
                }
                self.flush();
                match self.world.ask() {
                    Some(a) => text(a),
                    None => return Err(Stop::NoAnswer),
                }
            }
            "text" => V::T(self.txt(h, x.unwrap())?),
            "number" => match self.expr(h, x.unwrap())? {
                V::T(t) => match parse_number(&t) {
                    Some(v) => V::F(v),
                    None => return bad(line, format!("\"{}\" is not a number (check first with is_number)", cut(&t, 60))),
                },
                v => v,
            },
            "is_number" => V::B(parse_number(&self.txt(h, x.unwrap())?).is_some()),
            "round" if a.list.len() == 2 => {
                let d = self.dec(h, &a.list[0])?;
                let n = self.int(h, &a.list[1])?;
                V::F(if n > 15 || n < -300 || !d.is_finite() {
                    d
                } else if n >= 0 {
                    format!("{:.*}", n as usize, d + (d.abs() * 1e-15).copysign(d)).parse().unwrap()
                } else {
                    let p = 10f64.powf(-n as f64);
                    (d / p).round() * p
                })
            }
            "round" | "floor" | "ceil" => match self.expr(h, x.unwrap())? {
                V::F(d) => {
                    let d = match n {
                        "round" => d.round(),
                        "floor" => d.floor(),
                        _ => d.ceil(),
                    };
                    if !(-9223372036854775808.0..9223372036854775808.0).contains(&d) {
                        return bad(line, BIG);
                    }
                    V::I(d as i64)
                }
                v => v,
            },
            "abs" => match self.expr(h, x.unwrap())? {
                V::F(d) => V::F(d.abs()),
                V::I(i) if i < 0 => self.math(Op::Sub, V::I(0), V::I(i), line)?,
                v => v,
            },
            "min" | "max" if a.list.len() > 1 => {
                let k = kind(&self.ty_of(h, e));
                let vals = a.list.iter().map(|x| self.coerced(h, x, k)).collect::<R<Vec<V>>>()?;
                let better = |a: &V, b: &V| if n == "min" { compare(a, b).is_lt() } else { compare(a, b).is_gt() };
                vals.iter().skip(1).fold(vals[0].clone(), |b, v| if better(v, &b) { v.clone() } else { b })
            }
            "min" | "max" | "sum" | "pick" => {
                let l = l(&self.expr(h, x.unwrap())?);
                let v = l.v.borrow();
                match n {
                    "sum" if l.kind == K::F => V::F(v.iter().fold(0.0, |s, x| s + dec(x))),
                    "sum" => {
                        let mut s = V::I(0);
                        for x in v.iter() {
                            s = self.math(Op::Add, s, x.clone(), line)?;
                        }
                        s
                    }
                    "pick" if v.is_empty() => return bad(line, "can't pick from an empty list"),
                    "pick" => v[self.below(v.len() as u64) as usize].clone(),
                    _ if v.is_empty() => return bad(line, "this list is empty, so it has no smallest or biggest item"),
                    _ => {
                        let better = |a: &V, b: &V| if n == "min" { compare(a, b).is_lt() } else { compare(a, b).is_gt() };
                        v.iter().skip(1).fold(v[0].clone(), |b, v| if better(v, &b) { v.clone() } else { b })
                    }
                }
            }
            "sqrt" | "log" | "log10" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "exp" => {
                let d = self.dec(h, x.unwrap())?;
                if n == "sqrt" && d < 0.0 {
                    return bad(line, "can't take the square root of a negative number");
                }
                if n.starts_with("log") && d <= 0.0 {
                    return bad(line, "log needs a number above zero");
                }
                V::F(match n {
                    "sqrt" => d.sqrt(),
                    "log" => d.ln(),
                    "log10" => d.ln() * 0.434_294_481_903_251_8,
                    "sin" => d.sin(),
                    "cos" => d.cos(),
                    "tan" => d.tan(),
                    "asin" => d.asin(),
                    "acos" => d.acos(),
                    "atan" => d.atan(),
                    _ => d.exp(),
                })
            }
            "atan2" => V::F(self.dec(h, &a.list[0])?.atan2(self.dec(h, &a.list[1])?)),
            "random" if a.list.is_empty() => V::F((self.random() >> 11) as f64 / 9007199254740992.0),
            "random" => {
                let (x, y) = (self.int(h, &a.list[0])?, self.int(h, &a.list[1])?);
                let (x, y) = (x.min(y), x.max(y));
                V::I(x.wrapping_add(self.below((y as u64).wrapping_sub(x as u64).wrapping_add(1)) as i64))
            }
            "wait" => {
                let s = self.dec(h, x.unwrap())?;
                self.flush();
                self.world.wait(s);
                return Ok(None);
            }
            "time" => V::F(self.world.now()),
            "date" => text(self.world.date()),
            "args" => List::new(K::T, self.args.iter().map(text).collect()),
            "quit" => return Err(Stop::Quit),
            "clear" => return Ok(None),
            "fail" => {
                let m = self.txt(h, x.unwrap())?;
                let ours = self.prog.included[(line >> 20) as usize]; // the others stay as the program says them
                return if ours { bad(line, cut(&m, 1000)) } else { Err(Stop::Fail(line, cut(&m, 1000).to_string())) };
            }
            "color" => {
                let v = self.txt(h, x.unwrap())?;
                let c = self.txt(h, &a.list[1])?;
                if !["red", "green", "yellow", "blue", "pink", "cyan", "white", "gray", "bold"].contains(&&*c) {
                    return bad(
                        line,
                        format!("the color \"{}\" doesn't exist (try red, green, yellow, blue, pink, cyan, white, gray or bold)", cut(&c, 40)),
                    );
                }
                V::T(v)
            }
            "len" => {
                let v = self.expr(h, x.unwrap())?;
                self.length(&v)
            }
            "read_file" => {
                let f = self.txt(h, x.unwrap())?;
                self.fetch(&f);
                match self.files.get(&*f) {
                    Some(t) => text(t.strip_prefix('\u{feff}').unwrap_or(t)),
                    None => return bad(line, format!("can't read the file \"{}\" (No such file or directory)", long(&f))),
                }
            }
            "write_file" | "append_file" => {
                let f = self.txt(h, &a.list[0])?;
                let v = self.txt(h, &a.list[1])?;
                let folder = f.rsplit_once('/').map_or("", |x| x.0);
                if !folder.is_empty() && !self.is_folder(folder) || self.is_folder(&f) {
                    return bad(line, format!("can't write the file \"{}\" (No such file or directory)", long(&f)));
                }
                self.fetch(&f);
                let old = self.files.entry(f.to_string()).or_default();
                if n == "write_file" {
                    old.clear();
                }
                *old += &v;
                return Ok(None);
            }
            "file_exists" => {
                let f = self.txt(h, x.unwrap())?;
                self.fetch(&f);
                V::B(self.files.contains_key(&*f))
            }
            "folder_exists" => {
                let f = self.txt(h, x.unwrap())?;
                V::B(self.is_folder(&f))
            }
            "delete_file" => {
                let f = self.txt(h, x.unwrap())?;
                self.fetch(&f);
                self.gone.push(f.to_string());
                if self.files.remove(&*f).is_none() {
                    return bad(line, format!("can't delete the file \"{}\" (No such file or directory)", long(&f)));
                }
                return Ok(None);
            }
            "make_folder" => {
                let f = self.txt(h, x.unwrap())?;
                if self.files.contains_key(&*f) || f.is_empty() {
                    return bad(line, format!("can't make the folder \"{}\"", long(&f)));
                }
                for (i, _) in f.match_indices('/').chain([(f.len(), "")]).filter(|x| x.0 > 0) {
                    if !self.folders.iter().any(|x| **x == f[..i]) {
                        self.folders.push(f[..i].to_string());
                    }
                }
                return Ok(None);
            }
            "list_files" => {
                let f = self.txt(h, x.unwrap())?;
                if !self.is_folder(&f) {
                    return bad(line, format!("the folder \"{}\" doesn't exist", long(&f)));
                }
                let start = if &*f == "." { String::new() } else { format!("{f}/") };
                let all = self.files.keys().chain(&self.folders);
                let mut v: Vec<&str> = all.filter_map(|x| x.strip_prefix(&start)).filter(|x| !x.contains('/')).collect();
                let real = self.world.disk('l', &f).unwrap_or_default();
                v.extend(real.iter().map(|x| x.as_str()).filter(|x| !self.gone.contains(&(start.clone() + x))));
                v.sort();
                v.dedup();
                List::new(K::T, v.into_iter().map(text).collect())
            }
            _ => unreachable!("builtin {n}"),
        }))
    }

    /// Takes a file of the disk in memory, if there is one.
    fn fetch(&mut self, name: &str) {
        if !self.files.contains_key(name) && !self.gone.iter().any(|g| g == name) {
            if let Some(t) = self.world.disk('r', name) {
                self.files.insert(name.into(), t.concat());
            }
        }
    }
    fn is_folder(&mut self, name: &str) -> bool {
        name == "." || self.folders.iter().any(|x| x == name) || self.world.disk('d', name).is_some()
    }

    /// The functions under the modules that come with Colibri.
    #[inline(never)]
    fn native(&mut self, h: &Here, n: &str, a: &Args, line: u32) -> Option<R<Option<V>>> {
        let native = crate::included::native(n)?;
        let mut v = vec![];
        for x in &a.list {
            match self.expr(h, x) {
                Ok(x) => v.push(x),
                Err(e) => return Some(Err(e)),
            }
        }
        Some(match n {
            "_json_show" => {
                let mut s = String::new();
                self.json(&mut s, &v[0], 0, line).map(|_| Some(text(s)))
            }
            "_json_cut" => {
                let source = t(&v[0]);
                let mut c = crate::json::Cut::new(&source);
                match c.all() {
                    Ok(()) => Ok(Some(List::new(K::T, c.out.iter().map(text).collect()))),
                    Err(what) => bad(line, format!("this JSON is broken: {what} (line {} of the JSON)", c.row())),
                }
            }
            "_web_encode" => {
                let safe = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
                let s: String = t(&v[0]).bytes().map(|b| if safe(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                Ok(Some(text(s)))
            }
            "_web_run" => {
                let (address, method, headers, data, file) = (t(&v[0]), t(&v[1]), t(&v[2]), t(&v[3]), t(&v[4]));
                if !address.starts_with("http://") && !address.starts_with("https://") {
                    return Some(bad(line, format!("\"{}\" is not the address of a page (it must start with https://)", cut(&address, 200))));
                }
                self.flush();
                match self.world.web(&address, &method, &headers, &data) {
                    Err(e) => bad(line, e),
                    Ok(t) => {
                        if !file.is_empty() {
                            self.files.insert(file.to_string(), t);
                            return Some(Ok(Some(text(""))));
                        }
                        Ok(Some(text(t)))
                    }
                }
            }
            "_game_caller" => Ok(Some(V::I(self.at_line as i64))),
            _ if n.starts_with("_game_") => {
                let mut a = Game { gives: native.gives, ..Default::default() };
                for v in &v {
                    match v {
                        V::I(x) => a.numbers.push(*x as f64),
                        V::F(x) => a.numbers.push(*x),
                        V::B(x) => a.numbers.push(*x as u8 as f64),
                        V::T(x) => a.texts.push(x.clone()),
                        V::L(x) => {
                            let decimals = native.takes.contains('D'); // the same 8 bytes, for the C code
                            let number = |c: &V| match c {
                                V::I(c) if decimals => (*c as f64).to_bits() as i64,
                                V::I(c) => *c,
                                V::F(c) => c.to_bits() as i64,
                                _ => 0,
                            };
                            a.list = Some(x.v.borrow().iter().map(number).collect());
                        }
                        _ => unreachable!(),
                    }
                }
                self.flush();
                match self.world.game(&n[6..], a) {
                    Err(e) => bad(line, e),
                    Ok((x, texts)) => Ok(match native.gives {
                        'b' => Some(V::B(x != 0.0)),
                        'i' => Some(V::I(x as i64)),
                        'd' => Some(V::F(x)),
                        't' => Some(text(texts.concat())),
                        'T' => Some(List::new(K::T, texts.iter().map(text).collect())),
                        _ => None,
                    }),
                }
            }
            _ => bad(line, format!("`{}` doesn't work in a web page: get Colibri for your computer", native.alone().unwrap_or("web"))),
        })
    }
    /// Where to show an error: never inside a file that comes with Colibri.
    pub fn line(&self, code: u32) -> u32 {
        if self.prog.included.get((code >> 20) as usize) == Some(&true) { self.at_line } else { code }
    }

    #[inline(never)]
    fn method(&mut self, h: &Here, e: &Expr, on: V, n: &str, a: &Args) -> R<Option<V>> {
        let line = e.at.code();
        if n == "length" {
            return Ok(Some(self.length(&on)));
        }
        let x = a.list.first();
        Ok(Some(match &on {
            V::L(l) => match n {
                "add" => {
                    let v = self.coerced(h, x.unwrap(), l.kind)?;
                    l.v.borrow_mut().push(v);
                    return Ok(None);
                }
                "insert" => {
                    let i = self.int(h, x.unwrap())?;
                    let v = self.coerced(h, &a.list[1], l.kind)?;
                    let mut l = l.v.borrow_mut();
                    let i = if i == l.len() as i64 { l.len() } else { self.index(i, l.len(), line, "list", "item")? };
                    l.insert(i, v);
                    return Ok(None);
                }
                "remove" | "find" => {
                    let v = self.coerced(h, x.unwrap(), l.kind)?;
                    let i = l.v.borrow().iter().position(|y| same(y, &v, 0));
                    if n == "find" {
                        return Ok(Some(V::I(i.map_or(-1, |i| i as i64))));
                    }
                    if let Some(i) = i {
                        l.v.borrow_mut().remove(i);
                    }
                    return Ok(None);
                }
                "remove_at" => {
                    let i = self.int(h, x.unwrap())?;
                    let mut l = l.v.borrow_mut();
                    let i = self.index(i, l.len(), line, "list", "item")?;
                    l.remove(i)
                }
                "pop" => match l.v.borrow_mut().pop() {
                    Some(v) => v,
                    None => return bad(line, "this list is empty, there is nothing to pop"),
                },
                "sort" => {
                    l.v.borrow_mut().sort_by(order);
                    return Ok(None);
                }
                "sort_by" => {
                    if self.c.insts[h.inst].values.contains_key(&e.id) {
                        let V::N(f) = self.expr(h, x.unwrap())? else { unreachable!() };
                        self.sort_with(h, e, l, &f)?;
                    } else if let Kind::Text(f) = &x.unwrap().kind {
                        let mut l = l.v.borrow_mut();
                        if let Some(V::O(o)) = l.first() {
                            let i = self.c.things[o.thing].fields.iter().position(|y| y.0 == *f).unwrap();
                            let key = |v: &V| if let V::O(o) = v { o.f.borrow()[i].clone() } else { unreachable!() };
                            l.sort_by(|a, b| order(&key(a), &key(b)));
                        }
                    }
                    return Ok(None);
                }
                "clear" => {
                    l.v.borrow_mut().clear();
                    return Ok(None);
                }
                "reverse" => {
                    l.v.borrow_mut().reverse();
                    return Ok(None);
                }
                "shuffle" => {
                    let mut l = l.v.borrow_mut();
                    for i in (1..l.len()).rev() {
                        let j = self.below(i as u64 + 1) as usize;
                        l.swap(i, j);
                    }
                    return Ok(None);
                }
                "join" => {
                    let sep = x.map_or(Ok("".into()), |x| self.txt(h, x))?;
                    let v: Vec<Rc<str>> = l.v.borrow().iter().map(|x| self.to_text(x)).collect();
                    text(v.join(&*sep))
                }
                "copy" => List::new(l.kind, l.v.borrow().clone()),
                _ => unreachable!(),
            },
            V::T(s) => match n {
                "upper" | "lower" => {
                    // a-z plus the accented letters of western Europe, like the real one
                    let up = n == "upper";
                    let change = |c: char| match c {
                        'a'..='z' if up => c.to_ascii_uppercase(),
                        'A'..='Z' if !up => c.to_ascii_lowercase(),
                        'à'..='þ' if up && c != '÷' => char::from_u32(c as u32 - 32).unwrap(),
                        'À'..='Þ' if !up && c != '×' => char::from_u32(c as u32 + 32).unwrap(),
                        'œ' if up => 'Œ',
                        'Œ' if !up => 'œ',
                        c => c,
                    };
                    text(s.chars().map(change).collect::<String>())
                }
                "trim" => text(s.trim_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c))),
                "lines" => {
                    let mut v: Vec<&str> = s.split('\n').collect();
                    if v.last() == Some(&"") {
                        v.pop();
                    }
                    List::new(K::T, v.into_iter().map(|l| text(l.strip_suffix('\r').unwrap_or(l))).collect())
                }
                "split" => {
                    let Some(x) = x else {
                        let space = |c: char| c == ' ' || ('\t'..='\r').contains(&c);
                        return Ok(Some(List::new(K::T, s.split(space).filter(|x| !x.is_empty()).map(text).collect())));
                    };
                    let sep = self.txt(h, x)?;
                    if sep.is_empty() {
                        return bad(line, "split needs a separator, like split(\",\")");
                    }
                    List::new(K::T, s.split(&*sep).map(text).collect())
                }
                "replace" => {
                    let from = self.txt(h, x.unwrap())?;
                    let to = self.txt(h, &a.list[1])?;
                    if from.is_empty() { on.clone() } else { text(s.replace(&*from, &to)) }
                }
                "starts_with" => V::B(s.starts_with(&*self.txt(h, x.unwrap())?)),
                "ends_with" => V::B(s.ends_with(&*self.txt(h, x.unwrap())?)),
                "find" => {
                    let x = self.txt(h, x.unwrap())?;
                    V::I(s.find(&*x).map_or(-1, |i| letters(&s[..i]) as i64))
                }
                _ => unreachable!(),
            },
            V::M(m) => match n {
                "clear" => {
                    *m.m.borrow_mut() = Items::default();
                    return Ok(None);
                }
                "remove" => {
                    let k = self.coerced(h, x.unwrap(), m.key)?;
                    let m = &mut *m.m.borrow_mut();
                    if let Some(i) = m.place.remove(&Map::key(&k)) {
                        m.v[i] = None;
                    }
                    return Ok(None);
                }
                "copy" => {
                    let old = m.m.borrow();
                    let v: Vec<_> = old.v.iter().flatten().cloned().map(Some).collect();
                    let place = v.iter().enumerate().map(|(i, x)| (x.as_ref().unwrap().0.clone(), i)).collect();
                    V::M(Rc::new(Map { key: m.key, val: m.val, m: RefCell::new(Items { v, place }) }))
                }
                "keys" => List::new(m.key, m.m.borrow().v.iter().flatten().map(|x| unkey(&x.0)).collect()),
                "values" => List::new(m.val, m.m.borrow().v.iter().flatten().map(|x| x.1.clone()).collect()),
                "get" => {
                    let k = self.coerced(h, x.unwrap(), m.key)?;
                    let d = self.coerced(h, &a.list[1], m.val)?;
                    m.get(&Map::key(&k)).unwrap_or(d)
                }
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }))
    }
}
