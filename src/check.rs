//! Works out the type of everything, without the user writing any type.
//!
//! Each function is checked once per combination of argument types, so
//! `double(2)` and `double("ab")` become two separate, fully typed functions.
//!
//! Types are unknowns that get filled in as the program is read. When something
//! is needed before it is known (or when a whole number turns out to be a
//! decimal), we write down what we learned as a "hint" and read the program
//! again. The pass that needs no new hint is the good one.
//!
//! The type of a function that is a value is the set of the functions that can be
//! there. It grows like a whole number becomes a decimal. A call of such a value
//! checks each of them, so they need no type of their own.

use crate::syntax::{self, *};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Var(usize),
    Int,
    Dec,
    Bool,
    Text,
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Thing(usize),
    /// A function that is a value: all those that can be there, in order. A call is checked for each of them.
    Func(Vec<Fun>),
}
/// The thing that a function is in, and its name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fun {
    pub thing: Option<usize>,
    pub name: String,
}
const UNKNOWN: Ty = Ty::Var(usize::MAX);

struct Node {
    parent: Option<usize>,
    bind: Option<Ty>,
    origins: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VarRef {
    Local(usize),
    Global(usize),
    Field,
}

pub enum Code {
    Main,
    Func(Rc<Func>),
    Init,
}
pub struct Local {
    pub ty: Ty,
    pub is_loop: bool,
}
pub struct Inst {
    pub code: Code,
    pub thing: Option<usize>,
    pub args: Vec<Ty>,
    pub ret: Option<Ty>,
    pub params: Vec<usize>,
    pub locals: Vec<Local>,
    pub types: HashMap<u32, Ty>,
    pub calls: HashMap<u32, usize>,
    /// The calls of a value, with all that it can be. The type of the call is there when its result is used.
    pub values: HashMap<u32, Vec<(Fun, usize)>>,
    pub vars: HashMap<u32, VarRef>,
    reads: HashSet<usize>,
    pub callees: HashSet<usize>,
    at: Pos,
    /// What it does that only one core can do at a time.
    alone: Vec<String>,
}
impl Inst {
    /// The functions that this expression can call.
    pub fn called(&self, id: u32) -> impl Iterator<Item = usize> + '_ {
        self.calls.get(&id).copied().into_iter().chain(self.values.get(&id).into_iter().flatten().map(|f| f.1))
    }
}
pub struct ThingInfo {
    pub ast: Rc<Thing>,
    pub fields: Vec<(String, Ty)>,
    pub init: Option<usize>,
}

type Set = Option<HashSet<usize>>; // names that surely have a value; None = this line is never reached

struct Ctx {
    inst: usize,
    key: String,
    names: HashMap<String, usize>,
    assigned: Set,
    declared: HashSet<String>,
    globals: HashSet<String>,
    breaks: Vec<Vec<Set>>,
    has_ret: bool,
    parallel: bool,
    in_match: bool,
}

pub struct Checker {
    prog: Rc<Program>,
    nodes: Vec<Node>,
    hints: HashMap<String, Ty>,
    learned: Vec<(String, Ty)>,
    needed: Vec<(usize, Pos)>,
    guessed: Option<Pos>,
    pub insts: Vec<Inst>,
    index: HashMap<(Option<usize>, String, u32), Vec<usize>>, // thing, name, place
    pub things: Vec<ThingInfo>,
    main_names: HashMap<String, usize>,
    main_declared: HashSet<String>,
    main_calls: Vec<(usize, HashSet<usize>, Pos)>,
    map_keys: Vec<(Ty, Pos)>,
    deep: u32,
    pub shared: HashSet<usize>, // main variables used by functions
    /// The functions that read a value from a `store`, which makes new things by itself.
    pub makers: HashSet<usize>,
    /// Functions called from a `parallel`, and where.
    pub parallel: Vec<(usize, Pos)>,
    /// The program calls what is in a variable. If not, the name of a function without ( ) is always a mistake.
    calls_values: bool,
    /// Ready-to-use functions that are values: `abs` becomes a function that calls abs.
    ready: HashMap<(String, usize, u32), Rc<Func>>,
    /// The calls that are a whole line: nobody looks at what they give.
    lines: HashSet<u32>,
    /// How the last function that is a value was written, for the messages.
    function: Kind,
}

fn plural(n: usize, w: &str) -> String {
    format!("{n} {w}{}", if n == 1 { "" } else { "s" })
}

pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cost = if ca == b[j] { prev } else { 1 + prev.min(row[j]).min(row[j + 1]) };
            prev = row[j + 1];
            row[j + 1] = cost;
        }
    }
    row[b.len()]
}
pub fn closest<'a>(name: &str, options: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut best = options
        .map(|o| (distance(&name.to_lowercase(), &o.to_lowercase()), o))
        .filter(|(d, _)| *d <= 1 + name.chars().count() / 4)
        .collect::<Vec<_>>();
    best.sort();
    best.first().map(|b| b.1.to_string())
}

pub const BUILTINS: &[&str] = &[
    "print", "write", "ask", "number", "text", "is_number", "round", "floor", "ceil", "abs", "min", "max", "sum", "sqrt", "sin", "cos",
    "tan", "asin", "acos", "atan", "atan2", "exp", "log", "log10", "random", "pick", "wait", "time", "date", "args", "quit", "len",
    "read_file", "write_file", "append_file", "file_exists", "delete_file", "list_files", "make_folder", "folder_exists", "color", "clear", "fail",
];
const OTHER_NAMES: &[(&str, &str)] = &[
    ("str", "use text(...)"),
    ("int", "use number(...) for a text, or round(...) for a number"),
    ("float", "use number(...)"),
    ("input", "use ask(...)"),
    ("range", "use `1 to 10`"),
    ("println", "use print(...)"),
    ("printf", "use print(...)"),
    ("echo", "use print(...)"),
    ("sleep", "use wait(seconds)"),
    ("open", "use read_file(...) or write_file(...)"),
    ("exit", "use quit()"),
    ("sorted", "use list.sort()"),
    ("raise", "use fail(\"what went wrong\")"),
    ("throw", "use fail(\"what went wrong\")"),
    ("error", "use fail(\"what went wrong\")"),
    ("mkdir", "use make_folder(...)"),
    ("listdir", "use list_files(...)"),
    ("randint", "use random(1, 6)"),
    ("length", "use len(...)"),
    ("map", "write [f(x) for x in list]"),
    ("filter", "write [x for x in list if x > 0]"),
    ("size", "use len(...)"),
];

/// Something in a thing of an included module that only serves there.
fn hidden(thing: &str, name: &str) -> bool {
    crate::included::hidden(&format!("{thing}.{name}"))
}

/// Matches the values of a call with the names of the function.
pub fn match_args<'a>(what: &str, names: &[(&str, bool)], args: &'a Args, at: Pos) -> Res<Vec<Option<&'a Expr>>> {
    let mut out: Vec<Option<&Expr>> = vec![None; names.len()];
    if args.list.len() > names.len() {
        let msg = format!("`{what}` takes {}, but you gave {}", plural(names.len(), "value"), args.list.len());
        return err(args.list[names.len()].at, msg);
    }
    for (i, a) in args.list.iter().enumerate() {
        out[i] = Some(a);
    }
    for (n, a) in &args.named {
        let Some(i) = names.iter().position(|x| x.0 == n) else {
            let hint = match closest(n, names.iter().map(|x| x.0)) {
                Some(c) => format!("did you mean `{c}`?"),
                None => format!("it has: {}", names.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")),
            };
            return err_hint(a.at, format!("`{what}` has no `{n}`"), hint);
        };
        if out[i].is_some() {
            return err(a.at, format!("`{n}` is given twice"));
        }
        out[i] = Some(a);
    }
    if let Some(i) = (0..names.len()).find(|&i| out[i].is_none() && !names[i].1) {
        return err(at, format!("`{what}` also needs a value for `{}`", names[i].0));
    }
    Ok(out)
}

pub fn collect(body: &[Stmt], names: &mut HashSet<String>, globals: &mut HashSet<String>, ret: &mut bool) {
    let mut add = |e: &Expr| {
        if let Kind::Name(n) = &e.kind {
            names.insert(n.clone());
        }
    };
    for s in body {
        match &s.kind {
            Do::Assign(l, _) => l.iter().for_each(&mut add),
            Do::Change(e, ..) => add(e),
            Do::Global(g) => globals.extend(g.iter().cloned()),
            Do::Return(Some(_)) => *ret = true,
            _ => {}
        }
    }
    for s in body {
        match &s.kind {
            Do::If(_, a, b) => {
                collect(a, names, globals, ret);
                collect(b, names, globals, ret);
            }
            Do::Try(a, _, b) => {
                collect(a, names, globals, ret);
                collect(b, names, globals, ret);
            }
            Do::While(_, b) | Do::Repeat(_, b) | Do::For(_, _, b) => collect(b, names, globals, ret),
            Do::Match(_, cases, other) => cases.iter().map(|c| &c.body).chain(other).for_each(|b| collect(b, names, globals, ret)),
            _ => {}
        }
    }
}

/// Does the program call what is in a variable, a field or a list?
fn calls_values(prog: &Program) -> bool {
    let methods = prog.things.iter().flat_map(|t| &t.methods);
    let fields: HashSet<&str> = prog.things.iter().flat_map(|t| &t.fields).map(|f| f.0.as_str()).collect();
    let bodies: Vec<(&[Param], &[Stmt])> = prog.funcs.iter().chain(methods).map(|f| (&f.params[..], &f.body[..])).chain([(&[][..], &prog.main[..])]).collect();
    let mut names = HashSet::new();
    for (params, body) in &bodies {
        names.extend(params.iter().map(|p| p.name.clone()));
        collect(body, &mut names, &mut HashSet::new(), &mut false);
        walk(body, &mut |n| match n {
            syntax::Node::Stmt(Stmt { kind: Do::For(v, ..), .. }) | syntax::Node::Expr(Expr { kind: Kind::Each(_, v, ..), .. }) => names.extend(v.iter().map(|x| x.0.clone())),
            _ => {}
        });
    }
    let function = |n: &str| BUILTINS.contains(&n) || prog.funcs.iter().any(|f| f.name == n) || prog.things.iter().any(|t| t.name == n);
    let mut yes = false;
    for (params, body) in &bodies {
        walk(body, &mut |n| {
            let syntax::Node::Expr(e) = n else { return };
            yes |= match &e.kind {
                Kind::Call(n, _) => params.iter().any(|p| p.name == *n) || (names.contains(n) || fields.contains(n.as_str())) && !function(n.as_str()),
                Kind::Method(_, n, a) => fields.contains(n.as_str()) || n == "sort_by" && a.list.first().is_some_and(|x| !matches!(x.kind, Kind::Text(_))),
                Kind::CallIt(..) => true,
                _ => false,
            };
        });
    }
    yes
}

/// The values of a `match` that are written as they are.
#[derive(Clone, PartialEq)]
enum Written {
    Whole(i64, i64),
    Dec(f64),
    Text(String),
    Bool(bool),
}
fn written(e: &Expr) -> Option<Written> {
    Some(match &e.kind {
        Kind::Int(v) => Written::Whole(*v, *v),
        Kind::Dec(v) => Written::Dec(*v),
        Kind::Text(t) => Written::Text(t.clone()),
        Kind::Bool(b) => Written::Bool(*b),
        Kind::Neg(a) => match written(a)? {
            Written::Whole(v, _) => Written::Whole(-v, -v),
            Written::Dec(v) => Written::Dec(-v),
            _ => return None,
        },
        Kind::Range(a, b, None) => match (written(a)?, written(b)?) {
            (Written::Whole(a, _), Written::Whole(b, _)) => Written::Whole(a, b),
            _ => return None,
        },
        _ => return None,
    })
}
/// The numbers of `5` or `1 to 9`.
pub fn whole(e: &Expr) -> Option<(i64, i64)> {
    if let Some(Written::Whole(a, b)) = written(e) { Some((a, b)) } else { None }
}
/// Is all of `b` in `a`?
fn covers(a: &Written, b: &Written) -> bool {
    match (a, b) {
        (Written::Whole(a, z), Written::Whole(b, y)) => a <= b && y <= z,
        (Written::Whole(a, z), Written::Dec(d)) => *a as f64 <= *d && *d <= *z as f64,
        (a, b) => a == b,
    }
}
/// Does one of the cases always fit?
pub fn complete(cases: &[Case], other: &Option<Vec<Stmt>>) -> bool {
    let has = |b: bool| cases.iter().flat_map(|c| &c.values).any(|v| matches!(v.kind, Kind::Bool(x) if x == b));
    other.is_some() || has(true) && has(false)
}

fn e_at(e: &Error) -> Pos {
    Pos { line: e.line, col: e.col, file: e.file }
}

fn join(a: Set, b: Set) -> Set {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(a), Some(b)) => Some(a.intersection(&b).copied().collect()),
    }
}

/// Two ways to know the same thing: a decimal stays one, and functions add up.
fn both(old: Option<&Ty>, new: Ty) -> Ty {
    match (old, new) {
        (Some(Ty::Dec), _) => Ty::Dec,
        (Some(Ty::Func(a)), Ty::Func(b)) => Ty::Func(union(a, &b)),
        (_, new) => new,
    }
}
fn union(a: &[Fun], b: &[Fun]) -> Vec<Fun> {
    let mut all = [a, b].concat();
    all.sort();
    all.dedup();
    all
}

pub fn check(prog: Program) -> Res<Checker> {
    let mut c = Checker {
        calls_values: calls_values(&prog),
        ready: HashMap::new(),
        lines: HashSet::new(),
        function: Kind::SelfRef,
        prog: Rc::new(prog),
        nodes: vec![],
        hints: HashMap::new(),
        learned: vec![],
        needed: vec![],
        guessed: None,
        insts: vec![],
        index: HashMap::new(),
        things: vec![],
        main_names: HashMap::new(),
        main_declared: HashSet::new(),
        main_calls: vec![],
        map_keys: vec![],
        deep: 0,
        shared: HashSet::new(),
        makers: HashSet::new(),
        parallel: vec![],
    };
    for _ in 0..200 {
        let result = c.pass();
        let mut news = std::mem::take(&mut c.learned);
        let needed = std::mem::take(&mut c.needed);
        for (v, _) in &needed {
            let r = c.root(*v);
            if c.nodes[r].bind.is_some() {
                let t = c.hint_of(&Ty::Var(r));
                news.extend(c.nodes[r].origins.iter().map(|o| (o.clone(), t.clone())));
            }
        }
        let mut progress = false;
        for (k, t) in news {
            let t = both(c.hints.get(&k), t);
            if c.hints.get(&k) != Some(&t) {
                c.hints.insert(k, t);
                progress = true;
            }
        }
        if progress {
            continue;
        }
        if let (Some(at), Err(_)) = (c.guessed, &result) {
            return err_hint(at, "I can't tell what this list or map holds", "put something in it before using it");
        }
        result?;
        // Nothing new, but some things are still unknown: lists that stay empty can hold anything.
        for (v, at) in &needed {
            let r = c.root(*v);
            for o in c.nodes[r].origins.clone() {
                if o.contains('#') && !c.hints.contains_key(&o) {
                    c.hints.insert(o, Ty::Int);
                    c.guessed.get_or_insert(*at);
                    progress = true;
                }
            }
        }
        if progress {
            continue;
        }
        if let Some((_, at)) = needed.first() {
            return err_hint(*at, "I can't tell what kind of value this is", "does this function always call itself, without an end?");
        }
        c.finish()?;
        return Ok(c);
    }
    err(Pos { line: 1, col: 1, file: 0 }, "this program is too complicated for me to understand its types")
}

impl Checker {
    /// Functions that are never called: without a call, their types are unknown.
    pub fn unused(&self) -> Vec<String> {
        let mut v = vec![];
        let mine = |n: &str| !n.contains('.'); // not those of the packages
        for f in self.prog.funcs.iter().filter(|f| mine(&f.name)) {
            if !self.index.contains_key(&(None, f.name.clone(), f.at.code())) {
                v.push(f.name.clone());
            }
        }
        for (i, t) in self.prog.things.iter().enumerate().filter(|(_, t)| mine(&t.name)) {
            for f in t.methods.iter().filter(|f| !self.index.contains_key(&(Some(i), f.name.clone(), f.at.code()))) {
                v.push(format!("{}.{}", t.name, f.name));
            }
        }
        v
    }
    pub fn program(&self) -> Rc<Program> {
        self.prog.clone()
    }

    // -------------------------------------------------------------- types

    fn root(&self, mut v: usize) -> usize {
        while let Some(p) = self.nodes[v].parent {
            v = p;
        }
        v
    }
    fn fresh(&mut self) -> Ty {
        self.nodes.push(Node { parent: None, bind: None, origins: vec![] });
        Ty::Var(self.nodes.len() - 1)
    }
    fn var(&mut self, key: String) -> Ty {
        let hint = self.hints.get(&key).cloned();
        let bind = hint.and_then(|h| match h {
            Ty::Var(_) => None,
            Ty::List(e) => Some(Ty::List(Box::new(self.sub(&key, ".e", *e)))),
            Ty::Map(k, v) => Some(Ty::Map(Box::new(self.sub(&key, ".k", *k)), Box::new(self.sub(&key, ".v", *v)))),
            t => Some(t),
        });
        self.nodes.push(Node { parent: None, bind, origins: vec![key] });
        Ty::Var(self.nodes.len() - 1)
    }
    fn sub(&mut self, key: &str, part: &str, hint: Ty) -> Ty {
        let k = format!("{key}{part}");
        if hint != UNKNOWN {
            let hint = both(self.hints.get(&k), hint);
            self.hints.insert(k.clone(), hint);
        }
        self.var(k)
    }
    fn top(&self, t: &Ty) -> Ty {
        match t {
            Ty::Var(v) => {
                let r = self.root(*v);
                match &self.nodes[r].bind {
                    Some(b) => self.top(b),
                    None => Ty::Var(r),
                }
            }
            t => t.clone(),
        }
    }
    fn full(&self, t: &Ty) -> Ty {
        match self.top(t) {
            Ty::List(e) => Ty::List(Box::new(self.full(&e))),
            Ty::Map(k, v) => Ty::Map(Box::new(self.full(&k)), Box::new(self.full(&v))),
            t => t,
        }
    }
    fn hint_of(&self, t: &Ty) -> Ty {
        match self.top(t) {
            Ty::Var(_) => UNKNOWN,
            Ty::List(e) => Ty::List(Box::new(self.hint_of(&e))),
            Ty::Map(k, v) => Ty::Map(Box::new(self.hint_of(&k)), Box::new(self.hint_of(&v))),
            t => t,
        }
    }
    /// The final type. What is still unknown is never used, so any type will do.
    pub fn ty(&self, t: &Ty) -> Ty {
        match self.top(t) {
            Ty::Var(_) => Ty::Int,
            Ty::List(e) => Ty::List(Box::new(self.ty(&e))),
            Ty::Map(k, v) => Ty::Map(Box::new(self.ty(&k)), Box::new(self.ty(&v))),
            t => t,
        }
    }
    fn contains(&self, t: &Ty, v: usize) -> bool {
        match self.top(t) {
            Ty::Var(r) => r == v,
            Ty::List(e) => self.contains_in(&e, v),
            Ty::Map(k, w) => self.contains_in(&k, v) || self.contains_in(&w, v),
            _ => false,
        }
    }
    fn contains_in(&self, t: &Ty, v: usize) -> bool {
        matches!(t, Ty::Var(x) if self.root(*x) == v) || self.contains(t, v)
    }
    fn to_decimal(&mut self, v: usize) -> bool {
        self.widen(v, Ty::Dec)
    }
    /// More can go in this place than what we thought.
    fn widen(&mut self, v: usize, t: Ty) -> bool {
        let r = self.root(v);
        self.nodes[r].bind = Some(t.clone());
        let origins = self.nodes[r].origins.clone();
        let ok = !origins.is_empty();
        self.learned.extend(origins.into_iter().map(|o| (o, t.clone())));
        ok
    }
    /// Makes two types identical (used for what lists and maps hold).
    fn same(&mut self, a: &Ty, b: &Ty) -> bool {
        if let (Ty::Var(x), Ty::Var(y)) = (a, b) {
            let (x, y) = (self.root(*x), self.root(*y));
            if x == y {
                return true;
            }
            match (self.nodes[x].bind.clone(), self.nodes[y].bind.clone()) {
                (Some(p), Some(q)) => match (self.top(&p), self.top(&q)) {
                    (Ty::Int, Ty::Dec) => return self.to_decimal(x),
                    (Ty::Dec, Ty::Int) => return self.to_decimal(y),
                    (Ty::Func(f), Ty::Func(g)) if f != g => {
                        let all = Ty::Func(union(&f, &g));
                        return self.widen(x, all.clone()) && self.widen(y, all);
                    }
                    _ => {
                        if self.contains_in(&p, y) || self.contains_in(&q, x) || !self.same(&p, &q) {
                            return false;
                        }
                    }
                },
                (Some(p), None) => {
                    if self.contains_in(&p, y) {
                        return false;
                    }
                }
                (None, q) => {
                    if q.as_ref().is_some_and(|q| self.contains_in(q, x)) {
                        return false;
                    }
                    self.nodes[x].bind = q;
                }
            }
            let origins = std::mem::take(&mut self.nodes[y].origins);
            self.nodes[x].origins.extend(origins);
            self.nodes[y].parent = Some(x);
            return true;
        }
        match (self.top(a), self.top(b)) {
            (Ty::Var(v), t) | (t, Ty::Var(v)) => {
                if self.contains(&t, v) {
                    return false;
                }
                self.nodes[v].bind = Some(t);
                true
            }
            (Ty::Int, Ty::Dec) => matches!(a, Ty::Var(v) if self.to_decimal(*v)),
            (Ty::Dec, Ty::Int) => matches!(b, Ty::Var(v) if self.to_decimal(*v)),
            (Ty::Func(f), Ty::Func(g)) if f != g => {
                let all = union(&f, &g);
                let mut fits = |t: &Ty, own: &[Fun]| *own == all || matches!(t, Ty::Var(v) if self.widen(*v, Ty::Func(all.clone())));
                fits(a, &f) && fits(b, &g)
            }
            (Ty::List(x), Ty::List(y)) => self.same(&x, &y),
            (Ty::Map(k, v), Ty::Map(l, w)) => self.same(&k, &l) && self.same(&v, &w),
            (x, y) => x == y,
        }
    }
    /// Can a value of type `val` go in a place of type `place`?
    fn give(&mut self, place: &Ty, val: &Ty, at: Pos) -> bool {
        match (self.top(place), self.top(val)) {
            (Ty::Var(a), Ty::Var(b)) if a == b => true,
            (_, Ty::Var(b)) => {
                self.needed.push((b, at));
                true
            }
            (Ty::Dec, Ty::Int) => true,
            (Ty::Int, Ty::Dec) => matches!(place, Ty::Var(v) if self.to_decimal(*v)),
            (Ty::Func(old), Ty::Func(new)) => {
                let all = union(&old, &new);
                all == old || matches!(place, Ty::Var(v) if self.widen(*v, Ty::Func(all)))
            }
            (Ty::Var(a), t) => {
                if self.contains(&t, a) {
                    return false;
                }
                self.nodes[a].bind = Some(t);
                true
            }
            (x, y) => self.same(&x, &y),
        }
    }
    /// The type if it is known. If not, remember that we want to know.
    fn need(&mut self, t: &Ty, at: Pos) -> Option<Ty> {
        match self.top(t) {
            Ty::Var(v) => {
                self.needed.push((v, at));
                None
            }
            t => Some(t),
        }
    }
    pub fn describe(&self, t: &Ty) -> String {
        fn many(c: &Checker, t: &Ty) -> String {
            match c.top(t) {
                Ty::Var(_) => "something".into(),
                Ty::Int | Ty::Dec => "numbers".into(),
                Ty::Bool => "true/false".into(),
                Ty::Text => "texts".into(),
                Ty::List(e) => format!("lists of {}", many(c, &e)),
                Ty::Map(k, v) => format!("maps from {} to {}", many(c, &k), many(c, &v)),
                Ty::Thing(n) => format!("{}s", c.things[n].ast.name),
                Ty::Func(_) => "functions".into(),
            }
        }
        match self.top(t) {
            Ty::Var(_) => "something unknown".into(),
            Ty::Int | Ty::Dec => "a number".into(),
            Ty::Bool => "true/false".into(),
            Ty::Text => "a text".into(),
            Ty::List(e) => format!("a list of {}", many(self, &e)),
            Ty::Map(k, v) => format!("a map from {} to {}", many(self, &k), many(self, &v)),
            Ty::Thing(n) => format!("a {}", self.things[n].ast.name),
            Ty::Func(_) => "a function".into(),
        }
    }

    // -------------------------------------------------------------- one full reading

    fn pass(&mut self) -> Res<()> {
        self.nodes.clear();
        self.insts.clear();
        self.index.clear();
        self.things.clear();
        self.main_names.clear();
        self.main_calls.clear();
        self.map_keys.clear();
        self.shared.clear();
        self.makers.clear();
        self.parallel.clear();
        self.deep = 0;
        let prog = self.prog.clone();
        for t in &prog.things {
            let mut fields = vec![];
            for (n, ..) in &t.fields {
                let v = self.var(format!("thing {}.{n}", t.name));
                fields.push((n.clone(), v));
            }
            self.things.push(ThingInfo { ast: t.clone(), fields, init: None });
        }
        let mut declared = HashSet::new();
        let mut globals = HashSet::new();
        collect(&prog.main, &mut declared, &mut globals, &mut false);
        self.main_declared = declared.clone();
        self.new_inst(Code::Main, None, vec![], None, Pos { line: 1, col: 1, file: 0 });
        let mut cx = Ctx {
            inst: 0,
            key: "main".into(),
            names: HashMap::new(),
            assigned: Some(HashSet::new()),
            declared,
            globals: HashSet::new(),
            breaks: vec![],
            has_ret: false,
            parallel: false,
            in_match: false,
        };
        self.block(&mut cx, &prog.main)
    }

    fn new_inst(&mut self, code: Code, thing: Option<usize>, args: Vec<Ty>, ret: Option<Ty>, at: Pos) -> usize {
        self.insts.push(Inst {
            code,
            thing,
            args,
            ret,
            params: vec![],
            locals: vec![],
            types: HashMap::new(),
            calls: HashMap::new(),
            values: HashMap::new(),
            vars: HashMap::new(),
            reads: HashSet::new(),
            callees: HashSet::new(),
            at,
            alone: vec![],
        });
        self.insts.len() - 1
    }

    /// Checks that need the whole program.
    fn finish(&mut self) -> Res<()> {
        for (t, at) in &self.map_keys {
            if !matches!(self.top(t), Ty::Var(_) | Ty::Int | Ty::Text) {
                return err(*at, format!("the keys of a map must be texts or whole numbers, not {}", self.describe(t)));
            }
        }
        for i in 0..self.insts.len() {
            if matches!(self.insts[i].code, Code::Init) && self.reach(i).contains(&i) {
                let name = &self.things[self.insts[i].thing.unwrap()].ast.name;
                return err_hint(
                    self.insts[i].at,
                    format!("a {name} would contain a {name}, which contains a {name}... without end"),
                    "use a list instead, like `children = []`",
                );
            }
        }
        for (f, at) in &self.parallel {
            let mut all = self.reach(*f);
            all.insert(*f);
            if let Some((name, why)) = all.iter().find_map(|i| match &self.insts[*i].code {
                Code::Func(g) => self.insts[*i].alone.first().map(|w| (g.name.clone(), w)),
                _ => None,
            }) {
                return err_hint(*at, format!("`{name}` can't run in a `parallel`: {why}"), "give the result with `return`, and use it after the loop");
            }
        }
        for (f, set, at) in std::mem::take(&mut self.main_calls) {
            let mut all = self.reach(f);
            all.insert(f);
            for g in all.iter().flat_map(|i| &self.insts[*i].reads) {
                if !set.contains(g) {
                    let name = self.main_names.iter().find(|x| x.1 == g).unwrap().0;
                    return err_hint(
                        at,
                        format!("this uses `{name}`, which may not have a value yet"),
                        format!("move `{name} = ...` above this line"),
                    );
                }
            }
        }
        // the first values of the fields of a new thing can call functions
        let starts: Vec<usize> = (0..self.insts.len()).filter(|i| matches!(self.insts[*i].code, Code::Init)).collect();
        for i in &self.makers {
            self.insts[*i].callees.extend(&starts);
        }
        Ok(())
    }
    /// Every function that can end up being called by this one.
    pub fn reach(&self, from: usize) -> HashSet<usize> {
        let mut seen = HashSet::new();
        let mut todo: Vec<usize> = self.insts[from].callees.iter().copied().collect();
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(&self.insts[i].callees);
            }
        }
        seen
    }

    fn call(&mut self, cx: &mut Ctx, callee: usize, at: Pos) {
        self.insts[cx.inst].callees.insert(callee);
        if cx.parallel {
            self.parallel.push((callee, at));
        }
        if cx.inst == 0 {
            if let Some(s) = &cx.assigned {
                self.main_calls.push((callee, s.clone(), at));
            }
        }
    }

    fn func(&mut self, cx: &Ctx, f: &Rc<Func>, thing: Option<usize>, args: Vec<Ty>, id: u32, at: Pos) -> Res<usize> {
        let slot = (thing, f.name.clone(), f.at.code());
        let full: Vec<Ty> = args.iter().map(|a| self.full(a)).collect();
        for &i in self.index.get(&slot).into_iter().flatten() {
            if self.insts[i].args.iter().map(|a| self.full(a)).eq(full.iter().cloned()) {
                return Ok(i);
            }
        }
        self.deep += 1;
        if self.deep > 250 || self.insts.len() > 20000 {
            return err(at, format!("`{}` calls itself with a different kind of value each time, without end", f.name));
        }
        let mut key = format!("{}{}{full:?}", thing.map_or(String::new(), |t| format!("{}.", self.things[t].ast.name)), f.name);
        if key.contains("Var(") {
            // the numbers of unknowns change between readings, the place in the program does not
            key = format!("{}<{}:{id}", f.name, cx.key);
        }
        let mut cx = Ctx {
            inst: 0,
            key,
            names: HashMap::new(),
            assigned: Some(HashSet::new()),
            declared: HashSet::new(),
            globals: HashSet::new(),
            breaks: vec![],
            has_ret: false,
            parallel: false,
            in_match: false,
        };
        collect(&f.body, &mut cx.declared, &mut cx.globals, &mut cx.has_ret);
        let ret = if cx.has_ret { Some(self.var(format!("{}:return", cx.key))) } else { None };
        cx.inst = self.new_inst(Code::Func(f.clone()), thing, args.clone(), ret, f.at);
        self.index.entry(slot).or_default().push(cx.inst);
        for (p, a) in f.params.iter().zip(&args) {
            let v = self.local(&mut cx, &p.name, false);
            self.insts[cx.inst].params.push(v);
            let t = self.insts[cx.inst].locals[v].ty.clone();
            self.give(&t, a, at);
        }
        for g in &cx.globals {
            if !self.main_declared.contains(g) {
                return err_hint(f.at, format!("`global {g}`: there is no `{g}` in the main program"), format!("add `{g} = ...` at the top"));
            }
        }
        self.block(&mut cx, &f.body).map_err(|e| {
            let inside = |p: Pos| self.prog.included[p.file as usize];
            if !inside(e_at(&e)) || inside(at) {
                return e;
            }
            // the mistake is in what was given, not in a file that comes with Colibri
            Error { file: at.file, line: at.line, col: at.col, msg: format!("`{}` can't work with this: {}", f.name, e.msg), hint: None }
        })?;
        if cx.has_ret && cx.assigned.is_some() {
            return err_hint(f.at, format!("`{}` doesn't always return a value", f.name), "add a `return` at the end");
        }
        self.deep -= 1;
        Ok(cx.inst)
    }

    fn init_thing(&mut self, t: usize) -> Res<usize> {
        if let Some(i) = self.things[t].init {
            return Ok(i);
        }
        let ast = self.things[t].ast.clone();
        let i = self.new_inst(Code::Init, Some(t), vec![], None, ast.at);
        self.things[t].init = Some(i);
        let mut cx = Ctx {
            inst: i,
            key: format!("init {}", ast.name),
            names: HashMap::new(),
            assigned: Some(HashSet::new()),
            declared: HashSet::new(),
            globals: HashSet::new(),
            breaks: vec![],
            has_ret: false,
            parallel: false,
            in_match: false,
        };
        for (n, (_, _, e)) in ast.fields.iter().enumerate() {
            let v = self.given(&mut cx, e)?;
            let f = self.things[t].fields[n].1.clone();
            if !self.give(&f, &v, e.at) {
                return self.mismatch(&ast.fields[n].0, &f, &v, e.at);
            }
        }
        Ok(i)
    }

    // -------------------------------------------------------------- names

    fn local(&mut self, cx: &mut Ctx, name: &str, is_loop: bool) -> usize {
        let n = self.insts[cx.inst].locals.len();
        let key = if is_loop { format!("{}:{name}:{n}", cx.key) } else { format!("{}:{name}", cx.key) };
        let ty = self.var(key);
        self.insts[cx.inst].locals.push(Local { ty, is_loop });
        cx.names.insert(name.to_string(), n);
        if let Some(s) = &mut cx.assigned {
            s.insert(n);
        }
        n
    }
    fn main_var(&mut self, name: &str) -> usize {
        if let Some(i) = self.main_names.get(name) {
            return *i;
        }
        let ty = self.var(format!("main:{name}"));
        self.insts[0].locals.push(Local { ty, is_loop: false });
        let i = self.insts[0].locals.len() - 1;
        self.main_names.insert(name.to_string(), i);
        i
    }
    fn field(&self, thing: usize, name: &str) -> Option<Ty> {
        self.things[thing].fields.iter().find(|f| f.0 == name).map(|f| f.1.clone())
    }
    fn all_names(&self, cx: &Ctx) -> Vec<String> {
        let mut v: Vec<String> = cx.names.keys().cloned().collect();
        v.extend(self.main_names.keys().cloned());
        v.extend(self.main_declared.iter().cloned());
        if let Some(t) = self.insts[cx.inst].thing {
            v.extend(self.things[t].fields.iter().map(|f| f.0.clone()));
        }
        v.push("pi".into());
        v
    }

    fn read(&mut self, cx: &mut Ctx, name: &str, id: u32, at: Pos) -> Res<Ty> {
        let has = |cx: &Ctx, i: usize| cx.assigned.as_ref().is_none_or(|s| s.contains(&i));
        if let Some(&i) = cx.names.get(name) {
            if !has(cx, i) {
                return err_hint(
                    at,
                    format!("`{name}` may not have a value here"),
                    format!("give it a first value above, before the `if` or the loop: {name} = ..."),
                );
            }
            self.insts[cx.inst].vars.insert(id, VarRef::Local(i));
            return Ok(self.insts[cx.inst].locals[i].ty.clone());
        }
        if let Some(t) = self.insts[cx.inst].thing.filter(|_| !matches!(self.insts[cx.inst].code, Code::Init)) {
            if let Some(ty) = self.field(t, name) {
                self.insts[cx.inst].vars.insert(id, VarRef::Field);
                return Ok(ty);
            }
        }
        let local = cx.declared.contains(name) && !cx.globals.contains(name);
        if local && cx.inst != 0 && self.main_declared.contains(name) {
            return err_hint(
                at,
                format!("`{name}` belongs to the main program, this function can read it but not change it"),
                format!("to change it, add `global {name}` at the start of the function"),
            );
        }
        if local {
            return err_hint(at, format!("`{name}` has no value yet"), format!("write `{name} = ...` above this line"));
        }
        if cx.inst != 0 && self.main_declared.contains(name) {
            if self.held(cx, name) && self.function_named(cx, name).is_some_and(|f| f.thing.is_some()) {
                return self.two_meanings(name, at);
            }
            let i = self.main_var(name);
            self.shared.insert(i);
            self.insts[cx.inst].reads.insert(i);
            self.insts[cx.inst].vars.insert(id, VarRef::Global(i));
            return Ok(self.insts[0].locals[i].ty.clone());
        }
        if name == "pi" {
            return Ok(Ty::Dec);
        }
        let found = self.function_named(cx, name);
        if let Some(f) = found.clone().filter(|_| self.calls_values) {
            return Ok(Ty::Func(vec![f]));
        }
        if found.is_some() || self.prog.things.iter().any(|t| t.name == name) {
            return err_hint(at, format!("`{name}` needs ( ) to be used"), format!("{name}(...)"));
        }
        let names = self.all_names(cx);
        match closest(name, names.iter().map(|s| s.as_str())) {
            Some(c) => err_hint(at, format!("`{name}` doesn't exist"), format!("did you mean `{c}`?")),
            None => err_hint(at, format!("`{name}` doesn't exist"), format!("write `{name} = ...` first, or \"{name}\" if it is a text")),
        }
    }

    /// The function that this name means here. Inside a thing, its own come first.
    fn function_named(&self, cx: &Ctx, name: &str) -> Option<Fun> {
        let inst = &self.insts[cx.inst];
        let thing = inst.thing.filter(|k| matches!(inst.code, Code::Func(_)) && self.things[*k].ast.methods.iter().any(|m| m.name == name));
        let found = thing.is_some() || BUILTINS.contains(&name) || self.prog.funcs.iter().any(|f| f.name == name);
        found.then(|| Fun { thing, name: name.to_string() })
    }
    /// The function in a variable that this line can read.
    fn held(&self, cx: &Ctx, name: &str) -> bool {
        let inst = &self.insts[cx.inst];
        let own = cx.names.get(name).map(|i| &inst.locals[*i].ty);
        let field = || self.things[inst.thing.filter(|_| matches!(inst.code, Code::Func(_)))?].fields.iter().find(|f| f.0 == name).map(|f| &f.1);
        let main = || self.main_names.get(name).map(|i| &self.insts[0].locals[*i].ty);
        own.or_else(field).or_else(main).is_some_and(|t| matches!(self.top(t), Ty::Func(_)))
    }
    fn two_meanings<T>(&self, name: &str, at: Pos) -> Res<T> {
        err_hint(at, format!("`{name}` is a function, and also the name of a value here"), "give the value another name")
    }
    /// A function where it can't be a value: most often the ( ) are missing.
    fn no_call<T>(&self, e: &Expr) -> Res<T> {
        match &e.kind {
            Kind::Name(n) => err_hint(e.at, format!("`{n}` needs ( ) to be used"), format!("{n}(...)")),
            Kind::Field(_, n) => err_hint(e.at, format!("`{n}` needs ( ) to be used"), format!("{n}()")),
            _ => err_hint(e.at, "this is a function, it needs ( ) to be used", "add ( ) after it"),
        }
    }
    /// The same for a field: with a function, the ( ) are not always what is missing.
    fn field_mismatch<T>(&self, name: &str, old: &Ty, new: &Ty, at: Pos) -> Res<T> {
        match (self.top(new), &self.function) {
            (Ty::Func(_), Kind::Name(f) | Kind::Field(_, f)) if self.calls_values => {
                let hint = format!("start `{name}` with a function, like {name} = {f}, or write {f}(...) to give its result");
                err_hint(at, format!("`{name}` is {}, it can't become a function", self.describe(old)), hint)
            }
            _ => self.mismatch(name, old, new, at),
        }
    }
    fn mismatch<T>(&self, name: &str, old: &Ty, new: &Ty, at: Pos) -> Res<T> {
        if let Ty::Func(_) = self.top(new) {
            return self.no_call(&Expr { id: 0, at, kind: self.function.clone() });
        }
        let (o, n) = (self.describe(old), self.describe(new));
        if o == n {
            return err_hint(at, format!("this doesn't fit in `{name}`"), "decimal and whole numbers are mixed: write 1.0 instead of 1");
        }
        err_hint(at, format!("`{name}` is {o}, it can't become {n}"), "use another name for the new value")
    }

    fn assign(&mut self, cx: &mut Ctx, target: &Expr, val: &Ty, at: Pos) -> Res<()> {
        match &target.kind {
            Kind::Name(name) => {
                let in_method = self.insts[cx.inst].thing;
                let ty = if let Some(&i) = cx.names.get(name) {
                    if let Some(s) = &mut cx.assigned {
                        s.insert(i);
                    }
                    self.insts[cx.inst].vars.insert(target.id, VarRef::Local(i));
                    self.insts[cx.inst].locals[i].ty.clone()
                } else if let Some(ty) = in_method.and_then(|t| self.field(t, name)) {
                    self.insts[cx.inst].vars.insert(target.id, VarRef::Field);
                    ty
                } else if cx.globals.contains(name) && cx.inst != 0 {
                    let i = self.main_var(name);
                    self.shared.insert(i);
                    self.insts[cx.inst].vars.insert(target.id, VarRef::Global(i));
                    self.insts[cx.inst].alone.push(format!("it changes `{name}`, which belongs to the whole program"));
                    self.insts[0].locals[i].ty.clone()
                } else {
                    let i = if cx.inst == 0 {
                        let i = self.main_var(name);
                        cx.names.insert(name.clone(), i);
                        if let Some(s) = &mut cx.assigned {
                            s.insert(i);
                        }
                        i
                    } else {
                        self.local(cx, name, false)
                    };
                    self.insts[cx.inst].vars.insert(target.id, VarRef::Local(i));
                    self.insts[cx.inst].locals[i].ty.clone()
                };
                if !self.give(&ty, val, at) {
                    return self.mismatch(name, &ty, val, at);
                }
                Ok(())
            }
            Kind::Field(_, name) => {
                let ty = self.given(cx, target)?;
                if name == "length" && !matches!(self.top(&ty), Ty::Var(_)) {
                    if let Kind::Field(o, _) = &target.kind {
                        let ot = self.insts[cx.inst].types.get(&o.id).cloned();
                        if ot.is_some_and(|o| !matches!(self.top(&o), Ty::Thing(_))) {
                            return err(target.at, "the length can't be changed directly");
                        }
                    }
                }
                if !self.give(&ty, val, at) {
                    return self.field_mismatch(name, &ty, val, at);
                }
                Ok(())
            }
            Kind::Index(obj, idx) => {
                let o = self.expr(cx, obj)?;
                let i = self.expr(cx, idx)?;
                let item = match self.need(&o, obj.at) {
                    None => return Ok(()),
                    Some(Ty::Text) => return err_hint(target.at, "a letter of a text can't be changed", "make a new text, for example with replace"),
                    Some(Ty::List(e)) => {
                        self.want_num(&i, idx.at)?;
                        *e
                    }
                    Some(Ty::Map(k, v)) => {
                        self.key(&k, &i, idx.at)?;
                        *v
                    }
                    Some(t) => return err(target.at, format!("[ ] doesn't work on {}", self.describe(&t))),
                };
                self.insts[cx.inst].types.insert(target.id, item.clone());
                self.item(&item, val, at)
            }
            _ => unreachable!(),
        }
    }
    /// Puts a value in a list or a map.
    fn item(&mut self, item: &Ty, val: &Ty, at: Pos) -> Res<()> {
        if self.give(item, val, at) {
            return Ok(());
        }
        if let Ty::Func(_) = self.top(val) {
            return self.no_call(&Expr { id: 0, at, kind: self.function.clone() });
        }
        let (i, v) = (self.describe(item), self.describe(val));
        if i == v {
            return err_hint(at, "whole and decimal numbers are mixed here", "write 1.0 instead of 1");
        }
        err(at, format!("everything inside must be the same kind: here it's {i}, but this is {v}"))
    }
    fn key(&mut self, key: &Ty, val: &Ty, at: Pos) -> Res<()> {
        match (self.top(key), self.top(val)) {
            (Ty::Int, Ty::Dec) => Ok(()), // checked while running
            (Ty::Var(_), Ty::Dec) => {
                self.same(key, &Ty::Int);
                Ok(())
            }
            _ => {
                if self.give(key, val, at) {
                    return Ok(());
                }
                err(at, format!("the keys of this map are {}, but this is {}", self.describe(key), self.describe(val)))
            }
        }
    }

    // -------------------------------------------------------------- lines

    fn block(&mut self, cx: &mut Ctx, body: &[Stmt]) -> Res<()> {
        for s in body {
            self.stmt(cx, s)?;
        }
        Ok(())
    }
    fn condition(&mut self, cx: &mut Ctx, e: &Expr) -> Res<()> {
        let t = self.expr(cx, e)?;
        match self.need(&t, e.at) {
            None | Some(Ty::Bool) => Ok(()),
            Some(t) => err_hint(e.at, format!("this must be true or false, but it is {}", self.describe(&t)), "compare it with something, like `x > 0`"),
        }
    }
    /// Runs the inside of a loop, gives back the state after a `break`.
    fn looped(&mut self, cx: &mut Ctx, body: &[Stmt]) -> Res<Set> {
        cx.breaks.push(vec![]);
        self.block(cx, body)?;
        Ok(cx.breaks.pop().unwrap().into_iter().fold(None, join))
    }
    fn stmt(&mut self, cx: &mut Ctx, s: &Stmt) -> Res<()> {
        match &s.kind {
            Do::Expr(e) => {
                self.lines.insert(e.id);
                self.any(cx, e)?;
            }
            Do::Match(what, cases, other) => {
                let t = self.given(cx, what)?;
                let mut above: Vec<(Written, u32)> = vec![];
                for v in cases.iter().flat_map(|c| &c.values) {
                    self.case(cx, what, &t, v)?;
                    let Some(w) = written(v) else { continue };
                    if matches!(w, Written::Whole(a, b) if a > b) {
                        return err_hint(v.at, "no number is between these two", "write the smallest one first, like `1 to 9`");
                    }
                    if let Some((_, line)) = above.iter().find(|a| covers(&a.0, &w)) {
                        return err_hint(v.at, format!("line {line} already has this value, so it is never used here"), "remove one of them");
                    }
                    above.push((w, v.at.line));
                }
                let before = cx.assigned.clone();
                let mut after = if complete(cases, other) { None } else { before.clone() };
                let outside = std::mem::replace(&mut cx.in_match, true);
                for b in cases.iter().map(|c| &c.body).chain(other) {
                    cx.assigned = before.clone();
                    self.block(cx, b)?;
                    after = join(after, cx.assigned.take());
                }
                cx.in_match = outside;
                cx.assigned = after;
            }
            Do::Assign(l, r) => {
                let mut vals = vec![];
                for e in r {
                    vals.push(self.given(cx, e)?);
                }
                for ((t, v), e) in l.iter().zip(vals).zip(r) {
                    self.assign(cx, t, &v, e.at)?;
                }
            }
            Do::Change(t, op, e) => {
                let old = self.expr(cx, t)?;
                let v = self.expr(cx, e)?;
                let new = self.math(*op, &old, &v, t.at, e.at)?;
                self.assign(cx, t, &new, e.at)?;
            }
            Do::If(c, a, b) => {
                self.condition(cx, c)?;
                let before = cx.assigned.clone();
                self.block(cx, a)?;
                let after = std::mem::replace(&mut cx.assigned, before);
                self.block(cx, b)?;
                cx.assigned = join(after, cx.assigned.take());
            }
            Do::While(c, b) => {
                self.condition(cx, c)?;
                let before = cx.assigned.clone();
                let broke = self.looped(cx, b)?;
                cx.assigned = if matches!(c.kind, Kind::Bool(true)) { broke } else { before };
            }
            Do::Repeat(n, b) => {
                if let Some(n) = n {
                    let t = self.expr(cx, n)?;
                    self.want_num(&t, n.at)?;
                }
                let before = cx.assigned.clone();
                let broke = self.looped(cx, b)?;
                cx.assigned = if n.is_none() { broke } else { before };
            }
            Do::For(names, e, b) => {
                let types = self.loop_types(cx, names.len(), e)?;
                let before = cx.assigned.clone();
                let saved = self.enter(cx, names, types, e.at);
                self.looped(cx, b)?;
                self.leave(cx, names, saved);
                cx.assigned = before;
            }
            Do::Return(v) => {
                if cx.inst == 0 {
                    return err_hint(s.at, "`return` only works inside a function", "to stop the program, use quit()");
                }
                match v {
                    Some(e) => {
                        let t = self.given(cx, e)?;
                        let ret = self.insts[cx.inst].ret.clone().unwrap();
                        if !self.give(&ret, &t, e.at) {
                            if let Ty::Func(_) = self.top(&t) {
                                return self.no_call(e);
                            }
                            return err(
                                e.at,
                                format!("this function returns {} elsewhere, but here it is {}", self.describe(&ret), self.describe(&t)),
                            );
                        }
                    }
                    None if cx.has_ret => return err(s.at, "this function returns a value elsewhere, so this `return` needs one too"),
                    None => {}
                }
                cx.assigned = None;
            }
            Do::Break | Do::Continue => {
                let state = cx.assigned.take();
                let Some(l) = cx.breaks.last_mut() else {
                    if cx.in_match {
                        return err_hint(s.at, "`break` and `continue` only work inside a loop", "a `match` stops by itself: remove this line");
                    }
                    return err(s.at, "`break` and `continue` only work inside a loop");
                };
                if matches!(s.kind, Do::Break) {
                    l.push(state);
                }
            }
            Do::Pass if self.all_names(cx).iter().any(|n| n == "pass") => {
                return err_hint(s.at, "this line does nothing", "to use a function, add ( ): pass()");
            }
            Do::Pass => {}
            Do::Global(_) if cx.inst == 0 => return err_hint(s.at, "`global` is only for functions", "you can remove this line"),
            Do::Global(_) => {}
            Do::Try(a, name, b) => {
                let before = cx.assigned.clone();
                self.block(cx, a)?;
                // the try can stop anywhere: the catch only knows what was there before
                let after = std::mem::replace(&mut cx.assigned, before);
                let names: Vec<(String, u32)> = name.iter().cloned().collect();
                let saved = self.enter(cx, &names, vec![Ty::Text], s.at);
                self.block(cx, b)?;
                self.leave(cx, &names, saved);
                cx.assigned = join(after, cx.assigned.take());
            }
        }
        Ok(())
    }
    /// Names that only live inside a loop (or a catch). `leave` gives back what they were before.
    fn enter(&mut self, cx: &mut Ctx, names: &[(String, u32)], types: Vec<Ty>, at: Pos) -> Vec<Option<usize>> {
        let mut saved = vec![];
        for ((n, id), t) in names.iter().zip(types) {
            saved.push(cx.names.get(n).copied());
            let i = self.local(cx, n, true);
            self.insts[cx.inst].vars.insert(*id, VarRef::Local(i));
            let ty = self.insts[cx.inst].locals[i].ty.clone();
            self.give(&ty, &t, at);
        }
        saved
    }
    fn leave(&mut self, cx: &mut Ctx, names: &[(String, u32)], saved: Vec<Option<usize>>) {
        for ((n, _), old) in names.iter().zip(saved).rev() {
            match old {
                Some(i) => cx.names.insert(n.clone(), i),
                None => cx.names.remove(n),
            };
        }
    }
    fn loop_types(&mut self, cx: &mut Ctx, n: usize, e: &Expr) -> Res<Vec<Ty>> {
        if let Kind::Range(a, b, step) = &e.kind {
            if n == 2 {
                return err(e.at, "`for` can only have one name with `to`");
            }
            let t = self.range(cx, a, b, step.as_deref())?;
            self.insts[cx.inst].types.insert(e.id, Ty::List(Box::new(t.clone())));
            return Ok(vec![t]);
        }
        let t = self.expr(cx, e)?;
        Ok(match self.need(&t, e.at) {
            None => (0..n).map(|_| self.fresh()).collect(),
            Some(Ty::List(x)) if n == 1 => vec![*x],
            Some(Ty::List(x)) => vec![Ty::Int, *x],
            Some(Ty::Text) if n == 1 => vec![Ty::Text],
            Some(Ty::Text) => vec![Ty::Int, Ty::Text],
            Some(Ty::Map(k, _)) if n == 1 => vec![*k],
            Some(Ty::Map(k, v)) => vec![*k, *v],
            Some(Ty::Int | Ty::Dec) => return err_hint(e.at, "I can't go through a number", "write `1 to n`, or use `repeat n`"),
            Some(t) => return err(e.at, format!("`for` can't go through {}", self.describe(&t))),
        })
    }
    fn range(&mut self, cx: &mut Ctx, a: &Expr, b: &Expr, step: Option<&Expr>) -> Res<Ty> {
        for e in [a, b] {
            let t = self.expr(cx, e)?;
            self.want_num(&t, e.at)?;
        }
        if let Some(s) = step {
            let t = self.expr(cx, s)?;
            self.want_num(&t, s.at)?;
            if self.top(&t) == Ty::Dec {
                return Ok(Ty::Dec);
            }
        }
        Ok(Ty::Int)
    }

    // -------------------------------------------------------------- values

    fn want_num(&mut self, t: &Ty, at: Pos) -> Res<()> {
        match self.need(t, at) {
            None | Some(Ty::Int | Ty::Dec) => Ok(()),
            Some(Ty::Text) => err_hint(at, "a number is needed here, but this is a text", "number(...) turns a text into a number"),
            Some(t) => err(at, format!("a number is needed here, but this is {}", self.describe(&t))),
        }
    }
    fn want(&mut self, t: &Ty, want: Ty, at: Pos) -> Res<()> {
        match self.need(t, at) {
            None => Ok(()),
            Some(t) if t == want => Ok(()),
            Some(t) => {
                let msg = format!("this must be {}, but it is {}", self.describe(&want), self.describe(&t));
                if want == Ty::Text {
                    return err_hint(at, msg, "text(...) turns anything into a text");
                }
                err(at, msg)
            }
        }
    }

    fn math(&mut self, op: Op, a: &Ty, b: &Ty, at: Pos, bt: Pos) -> Res<Ty> {
        let (Some(x), Some(y)) = (self.need(a, at), self.need(b, bt)) else {
            return Ok(self.fresh());
        };
        use Ty::*;
        Ok(match (op, &x, &y) {
            (Op::Add, Text, _) | (Op::Add, _, Text) => Text,
            (Op::Add, List(p), List(q)) => {
                if !self.same(p, q) {
                    return err(bt, format!("can't join {} and {}", self.describe(&x), self.describe(&y)));
                }
                x
            }
            (Op::Add, List(_), _) => return err_hint(bt, "can't add this to a list with +", "use list.add(...)"),
            (Op::Mul, Text, Int | Dec) | (Op::Mul, List(_), Int | Dec) => x,
            (Op::Div, Int | Dec, Int | Dec) => Dec,
            (_, Int, Int) => Int,
            (_, Int | Dec, Int | Dec) => Dec,
            _ => {
                let word = match op {
                    Op::Add => "add",
                    Op::Sub => "subtract",
                    Op::Mul => "multiply",
                    _ => "divide",
                };
                let msg = format!("can't {word} {} and {}", self.describe(&x), self.describe(&y));
                if x == Text || y == Text {
                    return err_hint(at, msg, "number(...) turns a text into a number");
                }
                return err(at, msg);
            }
        })
    }

    /// One value of a `match` on `what`.
    fn case(&mut self, cx: &mut Ctx, what: &Expr, t: &Ty, v: &Expr) -> Res<()> {
        if let Ty::Func(_) = self.top(t) {
            let c = self.given(cx, v)?;
            return if matches!(self.top(&c), Ty::Func(_) | Ty::Var(_)) { Ok(()) } else { self.no_call(what) };
        }
        if let Kind::Range(a, b, step) = &v.kind {
            if step.is_some() {
                return err(v.at, "`step` can't be used here");
            }
            self.range(cx, a, b, None)?;
            return self.want_num(t, what.at);
        }
        if let Kind::Name(n) = &v.kind {
            if ["default", "otherwise", "other"].contains(&n.as_str()) && !self.all_names(cx).contains(n) {
                return err_hint(v.at, format!("`{n}` doesn't exist here"), "use `else` for all the other values");
            }
        }
        // 1 or 2
        if let (Kind::Or(a, _), Some(p)) = (&v.kind, self.need(t, what.at)) {
            if p != Ty::Bool && !matches!(a.kind, Kind::Bin(Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge, ..)) {
                return err_hint(v.at, "`or` is not needed here", "put , between the values: 1, 2, 3");
            }
        }
        let c = self.expr(cx, v)?;
        let (Some(p), Some(q)) = (self.need(t, what.at), self.need(&c, v.at)) else { return Ok(()) };
        if matches!((&p, &q), (Ty::Int | Ty::Dec, Ty::Int | Ty::Dec)) || self.same(&p, &q) {
            return Ok(());
        }
        let hint = match (&p, &q) {
            (_, Ty::Bool) => "a `match` only looks for equal values: use `if` for a test",
            (_, Ty::List(_)) => "put , between the values, without [ ]",
            (Ty::Text, _) | (_, Ty::Text) => "number(...) turns a text into a number",
            _ => "check both sides",
        };
        err_hint(v.at, format!("can't compare {} with {}", self.describe(&p), self.describe(&q)), hint)
    }

    fn expr(&mut self, cx: &mut Ctx, e: &Expr) -> Res<Ty> {
        let t = self.given(cx, e)?;
        if let Ty::Func(_) = self.top(&t) {
            return self.no_call(e);
        }
        Ok(t)
    }
    /// A value that goes somewhere: only these can be functions.
    fn given(&mut self, cx: &mut Ctx, e: &Expr) -> Res<Ty> {
        match self.any(cx, e)? {
            Some(t) => {
                if let Ty::Func(_) = self.top(&t) {
                    self.function = e.kind.clone();
                }
                Ok(t)
            }
            None => {
                let calls = self.insts[cx.inst].values.get(&e.id);
                let quiet = calls.and_then(|v| v.iter().find(|f| self.insts[f.1].ret.is_none()));
                if let Some((f, _)) = quiet.filter(|_| calls.unwrap().len() > 1) {
                    return err(e.at, format!("`{}` can be called here, but it gives no value back", f.name));
                }
                let n = match &e.kind {
                    _ if quiet.is_some() => quiet.unwrap().0.name.as_str(),
                    Kind::Call(n, _) | Kind::Method(_, n, _) => n.as_str(),
                    _ => "this",
                };
                err(e.at, format!("`{n}` gives no value back, so it can't be used here"))
            }
        }
    }
    fn any(&mut self, cx: &mut Ctx, e: &Expr) -> Res<Option<Ty>> {
        let t = self.any_inner(cx, e)?;
        if let Some(t) = &t {
            self.insts[cx.inst].types.insert(e.id, t.clone());
        }
        Ok(t)
    }

    fn any_inner(&mut self, cx: &mut Ctx, e: &Expr) -> Res<Option<Ty>> {
        Ok(Some(match &e.kind {
            Kind::Int(_) => Ty::Int,
            Kind::Dec(_) => Ty::Dec,
            Kind::Bool(_) => Ty::Bool,
            Kind::Text(_) => Ty::Text,
            Kind::Interp(parts) => {
                for p in parts {
                    self.expr(cx, p)?;
                }
                Ty::Text
            }
            Kind::Name(n) => self.read(cx, n, e.id, e.at)?,
            Kind::SelfRef => match (self.insts[cx.inst].thing, &self.insts[cx.inst].code) {
                (Some(t), Code::Func(_)) => Ty::Thing(t),
                _ => return err(e.at, "`self` only works in a func inside a thing"),
            },
            Kind::List(items) => {
                let item = self.var(format!("{}#{}", cx.key, e.id));
                for i in items {
                    let t = self.given(cx, i)?;
                    self.item(&item, &t, i.at)?;
                }
                Ty::List(Box::new(item))
            }
            Kind::Each(v, names, list, test) => {
                let types = self.loop_types(cx, names.len(), list)?;
                let before = cx.assigned.clone();
                let saved = self.enter(cx, names, types, list.at);
                if let Some(t) = test {
                    self.condition(cx, t)?;
                }
                let item = self.var(format!("{}#{}", cx.key, e.id));
                let t = self.given(cx, v)?;
                self.item(&item, &t, v.at)?;
                self.leave(cx, names, saved);
                cx.assigned = before;
                Ty::List(Box::new(item))
            }
            Kind::Parallel(each) => {
                let Kind::Each(_, _, list, _) = &each.kind else { unreachable!() };
                let before = std::mem::replace(&mut cx.parallel, true);
                let t = self.expr(cx, each);
                cx.parallel = before;
                let t = t?;
                if !matches!(list.kind, Kind::Range(..)) {
                    let l = self.insts[cx.inst].types[&list.id].clone();
                    if let Some(k @ (Ty::Text | Ty::Map(..))) = self.need(&l, list.at) {
                        let hint = if k == Ty::Text { "cut it first: text.lines() or text.split(\",\")" } else { "use map.keys()" };
                        return err_hint(list.at, format!("`parallel` needs a list, but this is {}", self.describe(&k)), hint);
                    }
                }
                t
            }
            Kind::Pick(test, a, b) => {
                self.condition(cx, test)?;
                let r = self.var(format!("{}#{}", cx.key, e.id));
                let x = self.given(cx, a)?;
                self.give(&r, &x, a.at);
                let y = self.given(cx, b)?;
                if !self.give(&r, &y, b.at) {
                    for (t, e) in [(&x, a), (&y, b)] {
                        if let Ty::Func(_) = self.top(t) {
                            return self.no_call(e);
                        }
                    }
                    return err(b.at, format!("both sides must be the same kind: here {}, there {}", self.describe(&x), self.describe(&y)));
                }
                r
            }
            Kind::Map(items) => {
                let k = self.var(format!("{}#{}k", cx.key, e.id));
                let v = self.var(format!("{}#{}v", cx.key, e.id));
                self.map_keys.push((k.clone(), e.at));
                for (a, b) in items {
                    let t = self.expr(cx, a)?;
                    if self.top(&t) == Ty::Dec {
                        return err(a.at, "the keys of a map must be texts or whole numbers");
                    }
                    self.key(&k, &t, a.at)?;
                    let t = self.given(cx, b)?;
                    self.item(&v, &t, b.at)?;
                }
                Ty::Map(Box::new(k), Box::new(v))
            }
            Kind::Neg(a) => {
                let t = self.expr(cx, a)?;
                self.want_num(&t, a.at)?;
                self.top(&t)
            }
            Kind::Not(a) => {
                self.condition(cx, a)?;
                Ty::Bool
            }
            Kind::And(a, b) | Kind::Or(a, b) => {
                self.condition(cx, a)?;
                self.condition(cx, b)?;
                Ty::Bool
            }
            Kind::In(a, b) => {
                let x = self.expr(cx, a)?;
                if let Kind::Range(p, q, step) = &b.kind {
                    if step.is_some() {
                        return err(b.at, "`step` can't be used here");
                    }
                    self.want_num(&x, a.at)?;
                    self.range(cx, p, q, None)?;
                    return Ok(Some(Ty::Bool));
                }
                let l = self.expr(cx, b)?;
                match self.need(&l, b.at) {
                    None => {}
                    Some(Ty::Text) => self.want(&x, Ty::Text, a.at)?,
                    Some(Ty::List(i)) => self.item(&i, &x, a.at)?,
                    Some(Ty::Map(k, _)) => self.key(&k, &x, a.at)?,
                    Some(t) => return err(b.at, format!("`in` doesn't work with {}", self.describe(&t))),
                }
                Ty::Bool
            }
            Kind::Bin(op, a, b) => {
                let x = self.given(cx, a)?;
                let y = self.given(cx, b)?;
                let function = |c: &Self, t: &Ty| matches!(c.top(t), Ty::Func(_));
                if function(self, &x) && function(self, &y) && matches!(op, Op::Eq | Op::Ne) {
                    return Ok(Some(Ty::Bool));
                }
                if function(self, &x) && !matches!((op, self.top(&y)), (Op::Eq | Op::Ne, Ty::Var(_))) {
                    return self.no_call(a);
                }
                if function(self, &y) && !matches!((op, self.top(&x)), (Op::Eq | Op::Ne, Ty::Var(_))) {
                    return self.no_call(b);
                }
                if !matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
                    return Ok(Some(self.math(*op, &x, &y, a.at, b.at)?));
                }
                let (Some(p), Some(q)) = (self.need(&x, a.at), self.need(&y, b.at)) else {
                    return Ok(Some(Ty::Bool));
                };
                let nums = matches!((&p, &q), (Ty::Int | Ty::Dec, Ty::Int | Ty::Dec));
                if !nums && !self.same(&p, &q) {
                    let hint = if p == Ty::Text || q == Ty::Text { "number(...) turns a text into a number" } else { "check both sides" };
                    return err_hint(e.at, format!("can't compare {} with {}", self.describe(&p), self.describe(&q)), hint);
                }
                if !nums && p != Ty::Text && !matches!(op, Op::Eq | Op::Ne) {
                    return err(e.at, format!("can't say which is bigger between {} and {}", self.describe(&p), self.describe(&q)));
                }
                Ty::Bool
            }
            Kind::Range(a, b, step) => {
                if self.range(cx, a, b, step.as_deref())? == Ty::Dec {
                    return err(e.at, "a decimal `step` only works in a `for`");
                }
                let item = self.var(format!("{}#{}", cx.key, e.id));
                self.give(&item, &Ty::Int, e.at);
                Ty::List(Box::new(item))
            }
            Kind::Index(o, i) => {
                let t = self.expr(cx, o)?;
                if let Kind::Range(a, b, step) = &i.kind {
                    if step.is_some() {
                        return err(i.at, "`step` can't be used here");
                    }
                    self.range(cx, a, b, None)?;
                    return match self.need(&t, o.at) {
                        None => Ok(Some(self.fresh())),
                        Some(t @ (Ty::Text | Ty::List(_))) => Ok(Some(t)),
                        Some(t) => err(e.at, format!("can't take a part of {}", self.describe(&t))),
                    };
                }
                let it = self.expr(cx, i)?;
                match self.need(&t, o.at) {
                    None => self.fresh(),
                    Some(Ty::Text) => {
                        self.want_num(&it, i.at)?;
                        Ty::Text
                    }
                    Some(Ty::List(x)) => {
                        self.want_num(&it, i.at)?;
                        *x
                    }
                    Some(Ty::Map(k, v)) => {
                        self.key(&k, &it, i.at)?;
                        *v
                    }
                    Some(t) => return err(e.at, format!("[ ] doesn't work on {}", self.describe(&t))),
                }
            }
            Kind::Field(o, n) => {
                let t = self.expr(cx, o)?;
                match self.need(&t, o.at) {
                    None => self.fresh(),
                    Some(Ty::Thing(k)) => match self.field(k, n) {
                        Some(t) => t,
                        None => {
                            let th = &self.things[k].ast;
                            if th.methods.iter().any(|m| m.name == *n) {
                                if self.calls_values && !hidden(&th.name, n) {
                                    return Ok(Some(Ty::Func(vec![Fun { thing: Some(k), name: n.clone() }])));
                                }
                                return err_hint(e.at, format!("`{n}` needs ( ) to be used"), format!("{n}()"));
                            }
                            let all: Vec<&str> = th.fields.iter().map(|f| f.0.as_str()).filter(|f| !hidden(&th.name, f)).collect();
                            let hint = match closest(n, all.iter().copied()) {
                                Some(c) => format!("did you mean `{c}`?"),
                                None if all.is_empty() => {
                                    let own = th.methods.iter().filter(|m| !hidden(&th.name, &m.name)).map(|m| m.name.clone() + "()");
                                    format!("it has: {}", own.collect::<Vec<_>>().join(", "))
                                }
                                None => format!("it has: {}", all.join(", ")),
                            };
                            return err_hint(e.at, format!("a {} has no `{n}`", th.name), hint);
                        }
                    },
                    Some(Ty::List(_) | Ty::Text | Ty::Map(..)) if n == "length" => Ty::Int,
                    Some(t) => {
                        let names = methods(&t);
                        if names.contains(&n.as_str()) {
                            return err_hint(e.at, format!("`{n}` needs ( ) to be used"), format!("{n}()"));
                        }
                        return err(e.at, format!("{} has no `{n}`", self.describe(&t)));
                    }
                }
            }
            Kind::Call(n, a) => return self.call_name(cx, e, n, a),
            Kind::Method(o, n, a) => {
                let t = self.expr(cx, o)?;
                let Some(t) = self.need(&t, o.at) else {
                    a.list.iter().try_for_each(|x| self.given(cx, x).map(drop))?;
                    return Ok(Some(self.fresh()));
                };
                if let Ty::Thing(k) = t {
                    let th = self.things[k].ast.clone();
                    let Some(f) = th.methods.iter().find(|m| m.name == *n).cloned() else {
                        if let Some(t) = self.field(k, n) {
                            match self.need(&t, e.at) {
                                None => return Ok(Some(self.fresh())),
                                Some(Ty::Func(all)) => return self.call_value(cx, e, &all, a),
                                Some(_) => {}
                            }
                            return err_hint(e.at, format!("`{n}` is not a function"), "remove the ( )");
                        }
                        let hint = match closest(n, th.methods.iter().map(|m| m.name.as_str()).filter(|m| !hidden(&th.name, m))) {
                            Some(c) => format!("did you mean `{c}`?"),
                            None => format!("add `func {n}()` inside `thing {}`", th.name),
                        };
                        return err_hint(e.at, format!("a {} has no function `{n}`", th.name), hint);
                    };
                    return self.call_func(cx, e, &f, Some(k), a);
                }
                let mut types = vec![];
                // when the name is wrong, what is in the ( ) doesn't matter
                for (i, x) in a.list.iter().enumerate().filter(|_| methods(&t).contains(&n.as_str())) {
                    let item = matches!((&t, n.as_str(), i), (Ty::List(_), "add" | "remove" | "find" | "sort_by", 0) | (Ty::List(_), "insert", 1) | (Ty::Map(..), "get", 1));
                    types.push(if item { self.given(cx, x)? } else { self.expr(cx, x)? });
                }
                if let Some((n, _)) = a.named.first() {
                    return err(e.at, format!("`{n}=` can't be used here"));
                }
                return self.method(cx, e, o, &t, n, a, &types);
            }
            Kind::CallIt(f, a) => {
                let t = self.given(cx, f)?;
                return match self.need(&t, f.at) {
                    None => Ok(Some(self.fresh())),
                    Some(Ty::Func(all)) => self.call_value(cx, e, &all, a),
                    Some(_) => err(e.at, "only a function name can be followed by ( )"),
                };
            }
        }))
    }

    /// Calls what is in a value: any of these functions.
    fn call_value(&mut self, cx: &mut Ctx, e: &Expr, all: &[Fun], a: &Args) -> Res<Option<Ty>> {
        let mut types = HashMap::new();
        for x in a.list.iter().chain(a.named.iter().map(|x| &x.1)) {
            types.insert(x.id, self.given(cx, x)?);
        }
        self.call_each(cx, e, all, a, &types, !self.lines.contains(&e.id))
    }
    fn call_each(&mut self, cx: &mut Ctx, e: &Expr, all: &[Fun], a: &Args, types: &HashMap<u32, Ty>, used: bool) -> Res<Option<Ty>> {
        let mut found = vec![];
        for f in all {
            let list = f.thing.map_or(&self.prog.funcs, |k| &self.things[k].ast.methods);
            let own = list.iter().find(|x| x.name == f.name).cloned();
            let func = own.unwrap_or_else(|| self.ready_made(&f.name, a.list.len(), e.at));
            let i = self.call_with(cx, e, &func, f.thing, a, Some(types))?;
            found.push((f.clone(), i));
        }
        let gives: Vec<Option<Ty>> = found.iter().map(|f| self.insts[f.1].ret.clone()).collect();
        self.insts[cx.inst].values.insert(e.id, found);
        if !used || gives.iter().any(|t| t.is_none()) {
            return Ok(None);
        }
        if gives.len() == 1 {
            return Ok(gives.into_iter().next().unwrap());
        }
        let r = self.var(format!("{}#{}", cx.key, e.id));
        for (i, t) in gives.iter().flatten().enumerate() {
            if !self.give(&r, t, e.at) {
                let (x, y) = (self.describe(gives[0].as_ref().unwrap()), self.describe(t));
                return err_hint(e.at, format!("`{}` gives {x}, but `{}` gives {y}", all[0].name, all[i].name), "functions that are used at the same place must give the same kind");
            }
        }
        Ok(Some(r))
    }
    /// A function that only calls a ready-to-use one, with `n` values. Its line is the one of the call.
    fn ready_made(&mut self, name: &str, n: usize, at: Pos) -> Rc<Func> {
        let mut id = u32::MAX - self.ready.values().map(|f| f.params.len() as u32 + 1).sum::<u32>();
        let mut mk = |kind| (Expr { id, at, kind }, id -= 1).0;
        let mut make = || {
            let names: Vec<String> = (1..=n).map(|i| format!("x{i}")).collect();
            let list = names.iter().map(|x| mk(Kind::Name(x.clone()))).collect();
            let call = mk(Kind::Call(name.to_string(), Args { list, named: vec![] }));
            let quiet = ["print", "write", "wait", "quit", "clear", "fail", "write_file", "append_file", "delete_file", "make_folder"].contains(&name);
            let kind = if quiet { Do::Expr(call) } else { Do::Return(Some(call)) };
            let params = names.into_iter().map(|name| Param { name, default: None }).collect();
            Rc::new(Func { name: name.to_string(), at, params, body: vec![Stmt { at, kind }] })
        };
        let key = (name.to_string(), n, at.code());
        if !self.ready.contains_key(&key) {
            let f = make();
            self.ready.insert(key.clone(), f);
        }
        self.ready[&key].clone()
    }

    fn call_func(&mut self, cx: &mut Ctx, e: &Expr, f: &Rc<Func>, thing: Option<usize>, a: &Args) -> Res<Option<Ty>> {
        let i = self.call_with(cx, e, f, thing, a, None)?;
        self.insts[cx.inst].calls.insert(e.id, i);
        Ok(self.insts[i].ret.clone())
    }
    /// `known`: the types of the values, when they are for several functions.
    fn call_with(&mut self, cx: &mut Ctx, e: &Expr, f: &Rc<Func>, thing: Option<usize>, a: &Args, known: Option<&HashMap<u32, Ty>>) -> Res<usize> {
        let own = if known.is_some() { format!("{thing:?}{}", f.name) } else { String::new() };
        let names: Vec<(&str, bool)> = f.params.iter().map(|p| (p.name.as_str(), p.default.is_some())).collect();
        let vals = match_args(&f.name, &names, a, e.at)?;
        let mut types = vec![];
        for (k, (v, p)) in vals.iter().zip(&f.params).enumerate() {
            let default = || p.default.as_ref().unwrap();
            types.push(match (v, p.default.as_ref().map(|d| &d.kind)) {
                // a new empty one for each call, that can hold something else each time
                (None, Some(Kind::List(_))) => Ty::List(Box::new(self.var(format!("{}#{}{own}.{k}", cx.key, e.id)))),
                (None, Some(Kind::Map(_))) => {
                    let (a, b) = (self.var(format!("{}#{}{own}.{k}k", cx.key, e.id)), self.var(format!("{}#{}{own}.{k}v", cx.key, e.id)));
                    Ty::Map(Box::new(a), Box::new(b))
                }
                _ => match v.and_then(|v| known?.get(&v.id)) {
                    Some(t) => t.clone(),
                    None => self.given(cx, v.unwrap_or_else(default))?,
                },
            });
        }
        let i = self.func(cx, f, thing, types, e.id, e.at)?;
        self.call(cx, i, e.at);
        Ok(i)
    }

    /// Is there a function somewhere inside?
    fn has_function(&self, t: &Ty, seen: &mut HashSet<usize>) -> bool {
        match self.top(t) {
            Ty::Func(_) => true,
            Ty::List(e) => self.has_function(&e, seen),
            Ty::Map(_, v) => self.has_function(&v, seen),
            Ty::Thing(k) => seen.insert(k) && self.things[k].fields.iter().any(|f| self.has_function(&f.1, seen)),
            _ => false,
        }
    }

    fn call_name(&mut self, cx: &mut Ctx, e: &Expr, n: &str, a: &Args) -> Res<Option<Ty>> {
        let prog = self.prog.clone();
        let named = self.function_named(cx, n).is_some() || prog.things.iter().any(|t| t.name == n);
        let short = n.rsplit('.').next().unwrap();
        if named && self.held(cx, short) {
            return self.two_meanings(short, e.at);
        }
        // inside a thing, its own functions come first
        if let (Some(k), Code::Func(_)) = (self.insts[cx.inst].thing, &self.insts[cx.inst].code) {
            let th = self.things[k].ast.clone();
            if let Some(f) = th.methods.iter().find(|m| m.name == n) {
                return self.call_func(cx, e, f, Some(k), a);
            }
        }
        if let Some(f) = prog.funcs.iter().find(|f| f.name == n) {
            return self.call_func(cx, e, f, None, a);
        }
        if let Some(k) = prog.things.iter().position(|t| t.name == n) {
            let names: Vec<(&str, bool)> = prog.things[k].fields.iter().map(|f| (f.0.as_str(), true)).collect();
            let vals = match_args(n, &names, a, e.at)?;
            let init = self.init_thing(k)?;
            for (v, i) in vals.iter().zip(0..) {
                if let Some(v) = v {
                    let t = self.given(cx, v)?;
                    let f = self.things[k].fields[i].1.clone();
                    if !self.give(&f, &t, v.at) {
                        return self.field_mismatch(names[i].0, &f, &t, v.at);
                    }
                }
            }
            self.insts[cx.inst].calls.insert(e.id, init);
            self.call(cx, init, e.at);
            return Ok(Some(Ty::Thing(k)));
        }
        if let Some(f) = crate::included::native(n).filter(|_| self.prog.included[e.at.file as usize]) {
            if let Some(module) = f.alone() {
                self.insts[cx.inst].alone.push(format!("`{module}` works on one core only"));
            }
            if n == "_store_read" {
                self.makers.insert(cx.inst);
            }
            for (x, want) in a.list.iter().zip(f.takes.chars()) {
                let t = self.expr(cx, x)?;
                match want {
                    't' => self.want(&t, Ty::Text, x.at)?,
                    'i' | 'd' => self.want_num(&t, x.at)?,
                    'b' => self.want(&t, Ty::Bool, x.at)?,
                    'I' => {
                        if !self.give(&Ty::List(Box::new(Ty::Int)), &t, x.at) {
                            return err_hint(x.at, "this must be a list of whole numbers", "floor(...) turns a decimal number into a whole one");
                        }
                    }
                    'D' => {
                        if !self.give(&Ty::List(Box::new(Ty::Dec)), &t, x.at) {
                            return err(x.at, "this must be a list of numbers");
                        }
                    }
                    _ => {
                        if self.has_function(&t, &mut HashSet::new()) {
                            return err(x.at, "there is a function in it, and a function can't be saved");
                        }
                        self.need(&t, x.at);
                    }
                }
            }
            assert_eq!(a.list.len(), f.takes.len(), "{n}");
            return Ok(match f.gives {
                't' => Some(Ty::Text),
                'i' => Some(Ty::Int),
                'd' => Some(Ty::Dec),
                'b' => Some(Ty::Bool),
                'T' => Some(Ty::List(Box::new(Ty::Text))),
                _ => None,
            });
        }
        if !BUILTINS.contains(&n) {
            if self.all_names(cx).iter().any(|x| x == n) {
                let t = self.read(cx, n, e.id, e.at)?;
                match self.need(&t, e.at) {
                    None => return Ok(Some(self.fresh())),
                    Some(Ty::Func(all)) => return self.call_value(cx, e, &all, a),
                    Some(_) => {}
                }
            }
            if let Some(h) = OTHER_NAMES.iter().find(|o| o.0 == n) {
                return err_hint(e.at, format!("the function `{n}` doesn't exist"), h.1);
            }
            if self.all_names(cx).iter().any(|x| x == n) {
                return err_hint(e.at, format!("`{n}` is not a function"), "remove the ( )");
            }
            let all = prog.funcs.iter().map(|f| f.name.as_str()).chain(prog.things.iter().map(|t| t.name.as_str()));
            return match closest(n, all.chain(BUILTINS.iter().copied())) {
                Some(c) => err_hint(e.at, format!("the function `{n}` doesn't exist"), format!("did you mean `{c}`?")),
                None => err_hint(e.at, format!("the function `{n}` doesn't exist"), format!("make it with `func {n}(...)`")),
            };
        }
        if let Some((x, _)) = a.named.first() {
            return err(e.at, format!("`{x}=` can't be used with `{n}`"));
        }
        if n == "ask" || n == "quit" {
            if cx.parallel {
                return err_hint(e.at, format!("`{n}` can't be used in a `parallel`"), "do it before or after the loop");
            }
            self.insts[cx.inst].alone.push(format!("it uses `{n}`"));
        }
        let mut t = vec![];
        for x in &a.list {
            t.push(self.expr(cx, x)?);
        }
        let count = |lo: usize, hi: usize| -> Res<()> {
            if t.len() >= lo && t.len() <= hi {
                return Ok(());
            }
            let want = if lo == hi { plural(lo, "value") } else { format!("{lo} to {hi} values") };
            err(e.at, format!("`{n}` takes {want}, but you gave {}", t.len()))
        };
        let at = |i: usize| a.list[i].at;
        Ok(match n {
            "print" | "write" => None,
            "ask" => {
                count(0, 1)?;
                Some(Ty::Text)
            }
            "text" => {
                count(1, 1)?;
                Some(Ty::Text)
            }
            "number" => {
                count(1, 1)?;
                match self.need(&t[0], at(0)) {
                    None => Some(self.fresh()),
                    Some(Ty::Text) => Some(Ty::Dec),
                    Some(x @ (Ty::Int | Ty::Dec)) => Some(x),
                    Some(x) => return err(at(0), format!("can't turn {} into a number", self.describe(&x))),
                }
            }
            "is_number" => {
                count(1, 1)?;
                self.want(&t[0], Ty::Text, at(0))?;
                Some(Ty::Bool)
            }
            "round" if t.len() == 2 => {
                self.want_num(&t[0], at(0))?;
                self.want_num(&t[1], at(1))?;
                Some(Ty::Dec)
            }
            "round" | "floor" | "ceil" => {
                count(1, if n == "round" { 2 } else { 1 })?;
                self.want_num(&t[0], at(0))?;
                Some(Ty::Int)
            }
            "abs" => {
                count(1, 1)?;
                self.want_num(&t[0], at(0))?;
                Some(self.top(&t[0]))
            }
            "min" | "max" | "sum" | "pick" if t.len() == 1 => match self.need(&t[0], at(0)) {
                None => Some(self.fresh()),
                Some(Ty::List(x)) => {
                    if n != "pick" {
                        match self.need(&x, at(0)) {
                            None | Some(Ty::Int | Ty::Dec) => {}
                            Some(Ty::Text) if n != "sum" => {}
                            Some(_) => return err(at(0), format!("`{n}` doesn't work with {}", self.describe(&t[0]))),
                        }
                    }
                    Some(*x)
                }
                Some(x) => return err(at(0), format!("`{n}` needs a list, but this is {}", self.describe(&x))),
            },
            "min" | "max" if t.len() > 1 => {
                let mut r = Ty::Int;
                for (i, x) in t.iter().enumerate() {
                    self.want_num(x, at(i))?;
                    if self.top(x) == Ty::Dec {
                        r = Ty::Dec;
                    }
                }
                Some(r)
            }
            "min" | "max" | "sum" | "pick" => {
                count(1, 1)?;
                None
            }
            "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "exp" | "log" | "log10" => {
                count(1, 1)?;
                self.want_num(&t[0], at(0))?;
                Some(Ty::Dec)
            }
            "atan2" => {
                count(2, 2)?;
                self.want_num(&t[0], at(0))?;
                self.want_num(&t[1], at(1))?;
                Some(Ty::Dec)
            }
            "random" => {
                if t.is_empty() {
                    return Ok(Some(Ty::Dec));
                }
                if t.len() != 2 {
                    return err_hint(e.at, "`random` takes 0 or 2 values", "random(1, 6) gives a whole number from 1 to 6");
                }
                self.want_num(&t[0], at(0))?;
                self.want_num(&t[1], at(1))?;
                Some(Ty::Int)
            }
            "wait" => {
                count(1, 1)?;
                self.want_num(&t[0], at(0))?;
                None
            }
            "time" => {
                count(0, 0)?;
                Some(Ty::Dec)
            }
            "date" => {
                count(0, 0)?;
                Some(Ty::Text)
            }
            "args" => {
                count(0, 0)?;
                Some(Ty::List(Box::new(Ty::Text)))
            }
            "quit" => {
                count(0, 0)?;
                cx.assigned = None;
                None
            }
            "len" => {
                count(1, 1)?;
                match self.need(&t[0], at(0)) {
                    None | Some(Ty::List(_) | Ty::Map(..) | Ty::Text) => Some(Ty::Int),
                    Some(x) => return err(at(0), format!("{} has no length", self.describe(&x))),
                }
            }
            "clear" => {
                count(0, 0)?;
                None
            }
            "fail" => {
                count(1, 1)?;
                cx.assigned = None;
                None
            }
            "color" => {
                count(2, 2)?;
                self.want(&t[1], Ty::Text, at(1))?;
                Some(Ty::Text)
            }
            "list_files" => {
                count(1, 1)?;
                self.want(&t[0], Ty::Text, at(0))?;
                Some(Ty::List(Box::new(Ty::Text)))
            }
            "read_file" | "file_exists" | "delete_file" | "make_folder" | "folder_exists" => {
                count(1, 1)?;
                self.want(&t[0], Ty::Text, at(0))?;
                match n {
                    "read_file" => Some(Ty::Text),
                    "file_exists" | "folder_exists" => Some(Ty::Bool),
                    _ => None,
                }
            }
            "write_file" | "append_file" => {
                count(2, 2)?;
                self.want(&t[0], Ty::Text, at(0))?;
                None
            }
            _ => unreachable!("builtin {n}"),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn method(&mut self, cx: &mut Ctx, e: &Expr, o: &Expr, on: &Ty, n: &str, a: &Args, t: &[Ty]) -> Res<Option<Ty>> {
        let _ = o;
        let count = |lo: usize, hi: usize| -> Res<()> {
            if t.len() >= lo && t.len() <= hi {
                return Ok(());
            }
            let want = if lo == hi { plural(lo, "value") } else { format!("{lo} to {hi} values") };
            err(e.at, format!("`{n}` takes {want}, but you gave {}", t.len()))
        };
        let at = |i: usize| a.list[i].at;
        let list = |t: &Ty| Some(Ty::List(Box::new(t.clone())));
        Ok(match (on, n) {
            (Ty::List(_) | Ty::Text | Ty::Map(..), "length") => {
                count(0, 0)?;
                Some(Ty::Int)
            }
            (Ty::List(x), "add") => {
                count(1, 1)?;
                self.item(x, &t[0], at(0))?;
                None
            }
            (Ty::List(x), "insert") => {
                count(2, 2)?;
                self.want_num(&t[0], at(0))?;
                self.item(x, &t[1], at(1))?;
                None
            }
            (Ty::List(x), "remove") => {
                count(1, 1)?;
                self.item(x, &t[0], at(0))?;
                None
            }
            (Ty::List(x), "find") => {
                count(1, 1)?;
                self.item(x, &t[0], at(0))?;
                Some(Ty::Int)
            }
            (Ty::List(x), "remove_at") => {
                count(1, 1)?;
                self.want_num(&t[0], at(0))?;
                Some((**x).clone())
            }
            (Ty::List(x), "pop") => {
                count(0, 0)?;
                Some((**x).clone())
            }
            (Ty::List(x), "sort") => {
                count(0, 0)?;
                match self.need(x, e.at) {
                    None | Some(Ty::Int | Ty::Dec | Ty::Bool | Ty::Text) => None,
                    Some(Ty::Thing(k)) => {
                        let f = self.things[k].fields.first().map_or("name", |f| f.0.as_str());
                        return err_hint(e.at, "I don't know how to sort these", format!("choose what to look at: sort_by(\"{f}\")"));
                    }
                    Some(_) => return err(e.at, format!("can't sort {}", self.describe(on))),
                }
            }
            (Ty::List(x), "sort_by") => {
                count(1, 1)?;
                if let Ty::Func(all) = self.top(&t[0]) {
                    // it is called with each item, that has no expression of its own: `e` takes its place
                    let item = Args { list: vec![Expr { id: e.id, at: at(0), kind: Kind::SelfRef }], named: vec![] };
                    let Some(key) = self.call_each(cx, e, &all, &item, &HashMap::from([(e.id, (**x).clone())]), true)? else {
                        return err_hint(at(0), format!("`{}` gives no value back, so I can't sort with it", all[0].name), "it needs a `return`");
                    };
                    self.insts[cx.inst].types.insert(e.id, key.clone());
                    return match self.need(&key, at(0)) {
                        None | Some(Ty::Int | Ty::Dec | Ty::Bool | Ty::Text) => Ok(None),
                        Some(t) => err(at(0), format!("can't sort with `{}`, it gives {}", all[0].name, self.describe(&t))),
                    };
                }
                let Kind::Text(f) = &a.list[0].kind else {
                    return err_hint(at(0), "sort_by needs the name of a field", "players.sort_by(\"life\")");
                };
                match self.need(x, e.at) {
                    None => None,
                    Some(Ty::Thing(k)) => match self.field(k, f) {
                        None => return err(at(0), format!("a {} has no `{f}`", self.things[k].ast.name)),
                        Some(ty) => match self.need(&ty, at(0)) {
                            None | Some(Ty::Int | Ty::Dec | Ty::Bool | Ty::Text) => None,
                            Some(t) => return err(at(0), format!("can't sort by `{f}`, it is {}", self.describe(&t))),
                        },
                    },
                    Some(_) => return err_hint(e.at, "sort_by only works on a list of things", "use sort()"),
                }
            }
            (Ty::List(_), "clear" | "reverse" | "shuffle") | (Ty::Map(..), "clear") => {
                count(0, 0)?;
                None
            }
            (Ty::List(_), "join") => {
                count(0, 1)?;
                if !t.is_empty() {
                    self.want(&t[0], Ty::Text, at(0))?;
                }
                Some(Ty::Text)
            }
            (Ty::List(_) | Ty::Map(..), "copy") => {
                count(0, 0)?;
                Some(on.clone())
            }
            (Ty::Text, "upper" | "lower" | "trim") => {
                count(0, 0)?;
                Some(Ty::Text)
            }
            (Ty::Text, "lines") => {
                count(0, 0)?;
                list(&Ty::Text)
            }
            (Ty::Text, "split") => {
                count(0, 1)?;
                if !t.is_empty() {
                    self.want(&t[0], Ty::Text, at(0))?;
                }
                list(&Ty::Text)
            }
            (Ty::Text, "replace") => {
                count(2, 2)?;
                self.want(&t[0], Ty::Text, at(0))?;
                self.want(&t[1], Ty::Text, at(1))?;
                Some(Ty::Text)
            }
            (Ty::Text, "starts_with" | "ends_with" | "find") => {
                count(1, 1)?;
                self.want(&t[0], Ty::Text, at(0))?;
                Some(if n == "find" { Ty::Int } else { Ty::Bool })
            }
            (Ty::Map(k, _), "keys") => {
                count(0, 0)?;
                list(k)
            }
            (Ty::Map(_, v), "values") => {
                count(0, 0)?;
                list(v)
            }
            (Ty::Map(k, _), "remove") => {
                count(1, 1)?;
                self.key(k, &t[0], at(0))?;
                None
            }
            (Ty::Map(k, v), "get") => {
                count(2, 2)?;
                self.key(k, &t[0], at(0))?;
                self.item(v, &t[1], at(1))?;
                Some((**v).clone())
            }
            _ => {
                let hint = match (on, n) {
                    (Ty::List(_), "append" | "push") => "use add(...)".into(),
                    (Ty::List(_) | Ty::Text | Ty::Map(..), "contains" | "includes" | "has") => "use `in`: if x in list".into(),
                    (Ty::Text, "strip") => "use trim()".into(),
                    (Ty::List(_), "index") => "use find(...)".into(),
                    (Ty::List(_), "map") => "write [f(x) for x in list]".into(),
                    (Ty::List(_), "filter") => "write [x for x in list if x > 0]".into(),
                    (Ty::List(_), "each" | "forEach") => "write `for x in list`".into(),
                    (Ty::Map(..), "items") => "write `for key, value in map`".into(),
                    _ => match closest(n, methods(on).iter().copied()) {
                        Some(c) => format!("did you mean `{c}`?"),
                        None if methods(on).is_empty() => "there is nothing to call on this kind of value".into(),
                        None => format!("it has: {}", methods(on).join(", ")),
                    },
                };
                return err_hint(e.at, format!("{} has no function `{n}`", self.describe(on)), hint);
            }
        })
    }
}

fn methods(t: &Ty) -> &'static [&'static str] {
    match t {
        Ty::List(_) => &[
            "add", "insert", "remove", "remove_at", "pop", "find", "sort", "sort_by", "reverse", "shuffle", "join", "copy", "clear", "length",
        ],
        Ty::Text => &["upper", "lower", "trim", "split", "lines", "replace", "starts_with", "ends_with", "find", "length"],
        Ty::Map(..) => &["keys", "values", "get", "remove", "copy", "clear", "length"],
        _ => &[],
    }
}
