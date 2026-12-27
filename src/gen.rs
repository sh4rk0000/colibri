//! Typed program -> C. Every step gets its own temporary, so the order of
//! evaluation is always the order of the source; the C optimizer removes them.

use crate::alone::Alone;
use crate::check::*;
use crate::ranges::{self, hull, meet, Range, Ranges, ALL};
use crate::syntax::*;
pub use crate::syntax::{walk, walk_expr, Node};
use crate::web;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// The name of the file in `#line`, for all the files of the program: their number is in the line.
pub const LINE_NAME: &str = "coli-line";
/// What is around the lines of the main program: its start and its end belong to no line.
const NO_LINE: u32 = 0xfffff;

struct Gen<'a> {
    c: &'a Checker,
    out: String,
    texts: HashMap<String, usize>,
    text_defs: String,
    descs: HashMap<String, usize>,
    desc_defs: String,
    /// The functions that are values: each one has a number, in the C variable `N1`, `N2`...
    funs: Vec<Fun>,
    inst: usize,
    /// The copy of this function that it calls instead of itself, or 0.
    copy: u32,
    tmp: usize,
    /// Places like `list[i]` already known to be inside the list, by expression, and the list.
    fast: HashMap<u32, (String, String)>,
    /// The loops and the `try` around the current line. A try has the name of its C variable.
    around: Vec<Option<String>>,
    /// This function has a `try`: its variables must survive a jump.
    jumps: bool,
    /// The functions made for the loops on several cores, before all the others.
    workers: String,
    loops: usize,
    /// The functions that such a loop can call, and whether we are writing one of them.
    shared_work: HashSet<usize>,
    in_parallel: bool,
    /// The functions that can change the size of a list, or what a name of the main program or a
    /// field means.
    movers: HashSet<usize>,
    /// The list, map or thing that the last target is in.
    owner: Option<String>,
    /// For a web page (see web.rs): the functions that can wait, and what this one keeps in its frame.
    web: bool,
    pausing: HashSet<usize>,
    frame: Vec<(String, String)>,
    /// The variables that are in the frame now.
    framed: HashSet<usize>,
    /// The line being written can wait, so the values that it needs are in the frame too.
    can_wait: bool,
    /// Where to go back to: the number of the place, and its label. One list for each `try` around.
    places: Vec<Vec<(usize, String)>>,
    place_count: usize,
    /// The main variables that the current loop keeps in variables of its own, much faster than
    /// the memory, and whether it changes them.
    near: HashMap<usize, bool>,
    /// The main variables that each function uses, itself or by calling others.
    uses: Vec<HashSet<usize>>,
    /// In `for c in text`: the C variable with the first byte of `c`.
    letters: HashMap<VarRef, String>,
    /// The program has a `try`: after an error, somebody may still look at the main variables.
    tries: bool,
    /// The limits of the whole numbers: always, for the variables at this line, and for the
    /// values already written (by expression).
    ranges: Ranges,
    now: HashMap<VarRef, Range>,
    seen: HashMap<u32, Range>,
    /// This line is never reached.
    dead: bool,
    /// The things that need no memory of their own, and their C variables in this function.
    alone: Alone<'a>,
    stack: String,
    stack_size: usize,
    /// For `coli speed`: the C code says the line of the program that it comes from. 0: not wanted.
    at: u32,
}

/// What is done at each turn of a loop.
#[derive(Clone, Copy)]
enum Body<'a> {
    Lines(&'a [Stmt]),
    /// [value for x in list if test]: the C list, the type of its items, value, test
    Each(&'a str, &'a Ty, &'a Expr, Option<&'a Expr>),
}

fn kind_letter(t: &Ty) -> &'static str {
    match t {
        Ty::Int => "I",
        Ty::Dec => "F",
        Ty::Bool => "B",
        _ => "P",
    }
}
fn ctype(t: &Ty) -> String {
    match t {
        Ty::Int | Ty::Var(_) => "int64_t ".into(),
        Ty::Dec => "double ".into(),
        Ty::Bool => "uint8_t ".into(),
        Ty::Text => "Text *".into(),
        Ty::List(e) => format!("List{} *", kind_letter(e)),
        Ty::Map(..) => "Map *".into(),
        Ty::Thing(n) => format!("struct Thing{n} *"),
        Ty::Func(_) => "Fn *".into(),
    }
}
fn is_ptr(t: &Ty) -> bool {
    !matches!(t, Ty::Int | Ty::Dec | Ty::Bool)
}
fn to_val(v: &str, t: &Ty) -> String {
    let f = match t {
        Ty::Int | Ty::Bool => "i",
        Ty::Dec => "f",
        _ => "p",
    };
    format!("(Val){{.{f} = {v}}}")
}
fn slot(v: &str, t: &Ty) -> String {
    match t {
        Ty::Int => format!("{v}.i"),
        Ty::Bool => format!("(uint8_t){v}.i"),
        Ty::Dec => format!("{v}.f"),
        _ => format!("({}){v}.p", ctype(t)),
    }
}
fn slot_place(v: &str, t: &Ty) -> String {
    let f = match t {
        Ty::Int | Ty::Bool => "i",
        Ty::Dec => "f",
        _ => "p",
    };
    format!("{v}.{f}")
}
fn sign(op: Op) -> &'static str {
    match op {
        Op::Eq => "==",
        Op::Ne => "!=",
        Op::Lt => "<",
        Op::Le => "<=",
        Op::Gt => ">",
        Op::Ge => ">=",
        _ => unreachable!(),
    }
}
fn c_text(s: &str) -> String {
    let mut lit = String::from("\"");
    for b in s.bytes() {
        match b {
            b' '..=b'~' if !matches!(b, b'"' | b'\\' | b'?') => lit.push(b as char),
            _ => {
                let _ = write!(lit, "\\{b:03o}");
            }
        }
    }
    lit + "\""
}
fn is_text(t: &Ty) -> u8 {
    (*t == Ty::Text) as u8
}

/// Gives what goes in front (the runtime, the same for many programs) and the program itself.
/// `lines`: with the lines of the program, see speed.rs.
pub fn generate(c: &Checker, files: &[String], runtime: &str, web: bool, lines: bool) -> (String, String) {
    let shared_work = c.parallel.iter().flat_map(|(f, _)| c.reach(*f).into_iter().chain([*f])).collect();
    let pausing = if web { web::pausing(c) } else { HashSet::new() };
    let mut g = Gen {
        alone: Alone::new(c, &pausing, &shared_work),
        movers: movers(c),
        stack: String::new(),
        stack_size: 0,
        c,
        out: String::new(),
        texts: HashMap::new(),
        text_defs: String::new(),
        descs: HashMap::new(),
        desc_defs: String::new(),
        funs: vec![],
        inst: 0,
        copy: 0,
        tmp: 0,
        fast: HashMap::new(),
        around: vec![],
        jumps: false,
        workers: String::new(),
        loops: 0,
        shared_work,
        in_parallel: false,
        near: HashMap::new(),
        uses: uses(c),
        letters: HashMap::new(),
        tries: false,
        owner: None,
        web,
        pausing,
        frame: vec![],
        framed: HashSet::new(),
        can_wait: false,
        places: vec![],
        place_count: 0,
        ranges: Ranges::new(c),
        now: HashMap::new(),
        seen: HashMap::new(),
        dead: false,
        at: if lines { NO_LINE } else { 0 },
    };
    walk_all(c, &c.program(), &mut |_, n| g.tries |= matches!(n, Node::Stmt(Stmt { kind: Do::Try(..), .. })));
    let mut head = String::new();
    for i in 0..c.things.len() {
        let _ = writeln!(head, "struct Thing{i} {{");
        for (n, t) in &c.things[i].fields {
            let _ = writeln!(head, "    {}f_{n};", ctype(&c.ty(t)));
        }
        head.push_str("    char end;\n};\n");
    }
    let mut shared: Vec<usize> = c.shared.iter().copied().collect();
    shared.sort();
    head.push_str("static struct {\n");
    for i in &shared {
        let _ = writeln!(head, "    {}v{i};", ctype(&c.ty(&c.insts[0].locals[*i].ty)));
    }
    head.push_str("    void *end;\n} G;\n");
    for i in 1..c.insts.len() {
        let _ = writeln!(head, "{};", g.signature(i));
    }
    for i in 0..c.insts.len() {
        // copies that go inside the function in place of the calls to itself
        for n in (1..=g.copies(i)).rev() {
            let _ = writeln!(head, "{};", g.signature(i).replacen("static ", "INLINE ", 1).replacen(&format!("fn{i}("), &format!("fn{i}_{n}("), 1));
            g.function(i, n);
        }
        g.function(i, 0);
    }
    let included = c.program().included.clone();
    let name = |(f, inside): (&String, bool)| if inside { "NULL".into() } else { c_text(&f.replace('\\', "/")) };
    let names: Vec<String> = files.iter().zip(included).map(name).collect();
    let _ = writeln!(head, "static const char *const all_files[] = {{{}}};", names.join(", "));
    for (n, f) in g.funs.iter().enumerate() {
        let _ = writeln!(g.text_defs, "static Fn N{n} = {{{n}, {}, NULL}};", c_text(f.name.rsplit('.').next().unwrap()));
    }
    let threads = if g.loops > 0 { "#define THREADS 1\n" } else { "" };
    if web {
        let tries = if g.loops > 0 || g.tries { web::TRIES } else { "" };
        let code = web::finish(&(g.workers + &g.out));
        return (format!("{tries}{threads}{runtime}"), format!("{head}{}{}{code}{}", g.text_defs, g.desc_defs, web::START));
    }
    if lines {
        g.out.push_str("#line 1 \"\"\n");
    }
    let program = format!(
        "{head}{}{}{}{}\nint main(int argc, char **argv) {{\n    rt_init(argc, argv, __builtin_frame_address(0));\n    file_names = all_files;\n    root_start = &G;\n    root_words = sizeof G / sizeof(void *);\n    program();\n    before_exit();\n    return 0;\n}}\n",
        g.text_defs, g.desc_defs, g.workers, g.out
    );
    (format!("{threads}{runtime}"), program)
}

fn uses(c: &Checker) -> Vec<HashSet<usize>> {
    let own = |i: usize| c.insts[i].vars.values().filter_map(|v| if let VarRef::Global(v) = v { Some(*v) } else { None });
    (0..c.insts.len()).map(|i| own(i).chain(c.reach(i).into_iter().flat_map(own)).collect()).collect()
}
/// Visits all the functions, and says in which one it is.
pub fn walk_all<'a>(c: &'a Checker, prog: &'a Program, look: &mut dyn FnMut(usize, Node<'a>)) {
    for (n, inst) in c.insts.iter().enumerate() {
        match &inst.code {
            Code::Main => walk(&prog.main, &mut |x| look(n, x)),
            Code::Func(f) => walk(&f.body, &mut |x| look(n, x)),
            Code::Init => c.things[inst.thing.unwrap()].ast.fields.iter().for_each(|f| walk_expr(&f.2, &mut |x| look(n, x))),
        }
    }
}
fn movers(c: &Checker) -> HashSet<usize> {
    let alone = |i: &usize| {
        let inst = &c.insts[*i];
        let Code::Func(f) = &inst.code else { return false };
        let mut yes = c.makers.contains(i); // it puts what it reads in the list that it gets
        // a new decimal, bool or text somewhere changes nothing for the lists
        let moves = |t: &Expr| {
            let ty = inst.types.get(&t.id).map_or(Ty::Int, |t| c.ty(t));
            let place = matches!(t.kind, Kind::Index(..));
            !matches!(inst.vars.get(&t.id), Some(VarRef::Local(_))) && !matches!(ty, Ty::Dec | Ty::Bool | Ty::Text) && !(place && ty == Ty::Int)
        };
        walk(&f.body, &mut |n| match n {
            Node::Stmt(Stmt { kind: Do::Assign(l, _), .. }) => yes |= l.iter().any(moves),
            Node::Stmt(Stmt { kind: Do::Change(t, ..), .. }) => yes |= moves(t),
            Node::Expr(Expr { kind: Kind::Method(_, m, _), .. }) => yes |= RESIZE.contains(&m.as_str()) || MOVE.contains(&m.as_str()),
            _ => {}
        });
        yes
    };
    let first: HashSet<usize> = (0..c.insts.len()).filter(alone).collect();
    (0..c.insts.len()).filter(|i| first.contains(i) || c.reach(*i).iter().any(|j| first.contains(j))).collect()
}

impl Gen<'_> {
    fn line(&mut self, s: &str) {
        if self.at > 0 {
            // the lines of the modules that come with Colibri are not those of the user
            let name = if self.at == NO_LINE || self.c.program().included[(self.at >> 20) as usize] { "" } else { LINE_NAME };
            for l in s.split('\n') {
                let _ = writeln!(self.out, "#line {} \"{name}\"\n{l}", self.at);
            }
            return;
        }
        self.out.push_str(s);
        self.out.push('\n');
    }
    fn come_from(&mut self, at: Pos) {
        if self.at > 0 {
            self.at = at.code();
        }
    }
    fn new_tmp(&mut self) -> String {
        self.tmp += 1;
        format!("t{}", self.tmp)
    }
    fn hold(&mut self, t: &Ty, v: &str) -> String {
        let n = self.new_tmp();
        let (new, n) = self.var(&ctype(t), &n);
        self.line(&format!("{new}{n} = {v};"));
        self.def(&n, t);
        n
    }
    /// A C variable for a value: what to write in front of its first `=`, and its name.
    fn var(&mut self, c: &str, name: &str) -> (String, String) {
        if !self.can_wait {
            return (c.into(), name.into());
        }
        if !self.frame.iter().any(|f| f.1 == name) {
            self.frame.push((c.into(), name.into()));
        }
        (String::new(), format!("F->{name}"))
    }
    /// For web.rs: this C variable has a new value, maybe a pointer.
    fn def(&mut self, name: &str, t: &Ty) {
        if self.web && is_ptr(t) && !name.contains('>') {
            self.line(&format!("@def {name}"));
        }
    }
    fn open_loop(&mut self, s: &str) {
        if self.web {
            self.line("@loop");
        }
        self.line(s);
    }
    fn close_loop(&mut self) {
        self.line("}");
        if self.web {
            self.line("@end");
        }
    }
    /// Calls something that can wait. Then the page must get its turn back, and later we come back here.
    fn waiting(&mut self, call: &str) {
        if !self.can_wait {
            return self.line(call);
        }
        self.place_count += 1;
        let n = self.place_count;
        self.places.last_mut().unwrap().push((n, format!("a{n}")));
        self.line(&format!("a{n}:\n{call}\nif (pausing) {{\nF->at = {n};"));
        self.leave_try(true);
        self.line(&format!("pause_top = (char *)F;\nreturn{};\n}}", if self.gives() { " 0" } else { "" }));
    }
    fn gives(&self) -> bool {
        let inst = &self.c.insts[self.inst];
        inst.ret.is_some() || matches!(inst.code, Code::Init) && !self.alone.small[inst.thing.unwrap()]
    }
    /// Goes back to where the function was, when the page starts it again.
    fn go_back(places: &[(usize, String)]) -> String {
        let cases: String = places.iter().map(|(n, l)| format!("case {n}: goto {l};\n")).collect();
        if cases.is_empty() { cases } else { format!("if (waking) switch (F->at) {{\n{cases}}}\n") }
    }
    fn can_wait(&self, i: usize) -> bool {
        self.pausing.contains(&i)
    }
    fn ty_of(&self, e: &Expr) -> Ty {
        self.c.ty(&self.c.insts[self.inst].types[&e.id])
    }

    fn signature(&self, i: usize) -> String {
        let inst = &self.c.insts[i];
        let mut params = vec![];
        if let (Code::Init, Some(t)) = (&inst.code, inst.thing) {
            return if self.alone.small[t] { format!("static inline void fn{i}(struct Thing{t} *self)") } else { format!("static inline struct Thing{t} *fn{i}(void)") };
        }
        let gives = self.alone.gives(i);
        if gives {
            params.push(format!("{}out", ctype(&self.c.ty(inst.ret.as_ref().unwrap()))));
        }
        if let Some(t) = inst.thing {
            params.push(format!("struct Thing{t} *self"));
        }
        for (k, a) in inst.args.iter().enumerate() {
            params.push(format!("{}p{k}", ctype(&self.c.ty(a))));
        }
        let ret = inst.ret.as_ref().filter(|_| !gives).map_or("void ".to_string(), |t| ctype(&self.c.ty(t)));
        format!("static {ret}fn{i}({})", if params.is_empty() { "void".into() } else { params.join(", ") })
    }

    /// How many times a small function that calls itself is unrolled: a call costs more than its work.
    fn copies(&self, i: usize) -> u32 {
        let inst = &self.c.insts[i];
        let Code::Func(f) = &inst.code else { return 0 };
        if self.can_wait(i) {
            return 0;
        }
        let (mut size, mut calls, mut simple) = (0, 0, true);
        walk(&f.body, &mut |n| {
            size += 1;
            match n {
                Node::Stmt(s) => simple &= !matches!(s.kind, Do::Try(..) | Do::For(..) | Do::While(..) | Do::Repeat(..)),
                Node::Expr(e) => {
                    simple &= !matches!(e.kind, Kind::Parallel(_) | Kind::Each(..));
                    calls += (inst.calls.get(&e.id) == Some(&i)) as usize;
                }
            }
        });
        if !simple || calls == 0 {
            return 0;
        }
        let whole = |n| (0..=n).map(|n| calls.saturating_pow(n)).sum::<usize>().saturating_mul(size);
        (1..=2).rev().find(|n| whole(*n) <= 300).unwrap_or(0)
    }

    /// `copy`: see `copies`.
    fn function(&mut self, i: usize, copy: u32) {
        if !self.web {
            return self.function_lines(i, copy);
        }
        let before = std::mem::take(&mut self.out);
        self.frame.clear();
        self.framed.clear();
        self.places = vec![vec![]];
        self.can_wait = self.can_wait(i);
        self.function_lines(i, copy);
        let mut all = std::mem::replace(&mut self.out, before);
        // it needs more of the stack of the browser when it has many variables (no text of the program has this letter)
        all = all.replace('\u{1}', &(64 + self.tmp * 8 * 3usize.pow(self.copies(i))).to_string());
        if self.can_wait {
            let fields: String = self.frame.iter().map(|(c, n)| format!("{c}{n};\n")).collect();
            self.line(&format!("struct Frame{i} {{\nint at;\n{fields}}};"));
            let line = if let Code::Func(f) = &self.c.insts[i].code { f.at.code() } else { 0 };
            let start = format!("struct Frame{i} *F = pause_frame(sizeof *F, {line});\n{}", Self::go_back(&self.places[0]));
            all = all.replacen("@frame\n", &start, 1);
        }
        self.out.push_str(&all);
    }
    fn function_lines(&mut self, i: usize, copy: u32) {
        self.inst = i;
        self.copy = if copy == self.copies(i) { 0 } else { copy + 1 };
        self.tmp = 0;
        self.around.clear();
        self.jumps = false;
        self.now.clear();
        self.dead = false;
        self.in_parallel = self.shared_work.contains(&i);
        let c = self.c;
        let inst = &c.insts[i];
        match &inst.code {
            Code::Func(f) => self.come_from(f.at),
            Code::Init => self.come_from(c.things[inst.thing.unwrap()].ast.at),
            Code::Main => {}
        }
        let mut sig = if i == 0 { "static __attribute__((noinline)) void program(void)".into() } else { self.signature(i) };
        if copy > 0 {
            sig = sig.replacen("static ", "INLINE ", 1).replacen(&format!("fn{i}("), &format!("fn{i}_{copy}("), 1);
        }
        self.line(&format!("\n{sig} {{"));
        self.stack_size = 0;
        if self.web {
            self.line("@function");
            if inst.thing.is_some_and(|t| matches!(inst.code, Code::Func(_)) || self.alone.small[t]) {
                self.line("@def self");
            }
            if self.alone.gives(i) {
                self.line("@def out");
            }
            if self.can_wait {
                self.line("@frame");
            }
        }
        let top = self.out.len();
        if let Code::Init = inst.code {
            let t = inst.thing.unwrap();
            let info = &c.things[t];
            let mut vals = vec![];
            for (k, (_, at, e)) in info.ast.fields.iter().enumerate() {
                self.come_from(*at);
                let ty = c.ty(&info.fields[k].1);
                let v = self.coerced(e, &ty);
                vals.push(v);
            }
            let small = self.alone.small[t]; // then the caller has made it
            if !small {
                let make = self.new_thing(t);
                self.line(&format!("struct Thing{t} *self = {make};"));
            }
            for (v, (n, ..)) in vals.iter().zip(&info.ast.fields) {
                self.line(&format!("self->f_{n} = {v};"));
            }
            self.leave_frame();
            self.line(if small { "}" } else { "return self;\n}" });
            return self.open_stack(top);
        }
        let prog = c.program();
        walk(
            match &inst.code {
                Code::Func(f) => &f.body,
                _ => &prog.main,
            },
            &mut |n| self.jumps |= matches!(n, Node::Stmt(Stmt { kind: Do::Try(..), .. })),
        );
        for (k, l) in inst.locals.iter().enumerate() {
            if l.is_loop || (i == 0 && c.shared.contains(&k)) {
                continue;
            }
            let ty = c.ty(&l.ty);
            let init = match inst.params.iter().position(|p| *p == k) {
                Some(p) => self.convert(&format!("p{p}"), &c.ty(&inst.args[p]), &ty, 0),
                None => "0".into(),
            };
            if self.can_wait {
                self.framed.insert(k);
            }
            let init = if let (Ty::Thing(t), true) = (&ty, self.alone.is_var(i, VarRef::Local(k))) { self.on_stack(*t) } else { init };
            let (new, name) = self.var(&format!("{}{}", ctype(&ty), self.keep()), &format!("v{k}"));
            self.line(&format!("{new}{name} = {init};"));
            self.def(&name, &ty);
        }
        match &inst.code {
            Code::Main => {
                self.block(&prog.main);
                self.leave_frame();
            }
            Code::Func(f) => {
                if copy == 0 && c.reach(i).contains(&i) {
                    let room = if self.web { ", \u{1}" } else { "" };
                    self.line(&format!("STACK_CHECK({}{room});", f.at.code()));
                    if self.web {
                        self.line("@poll");
                    }
                }
                self.block(&f.body);
                if inst.ret.is_some() {
                    self.line("__builtin_unreachable();");
                } else {
                    self.leave_frame();
                }
            }
            Code::Init => {}
        }
        self.line("}");
        self.open_stack(top);
    }
    /// Writes the variables of `on_stack` at the top of their function.
    fn open_stack(&mut self, top: usize) {
        let all = std::mem::take(&mut self.stack);
        self.out.insert_str(top, &all);
    }
    /// A place on the stack for a thing: a pointer to a new C variable.
    fn on_stack(&mut self, t: usize) -> String {
        let n = self.new_tmp();
        let _ = writeln!(self.stack, "struct Thing{t} u{n};");
        let size = self.c.things[t].fields.len();
        self.stack_size += size;
        self.tmp += size; // see `function`
        format!("(&u{n})")
    }
    /// A place for the new thing that `e` gives.
    fn room(&mut self, t: usize, e: &Expr) -> String {
        // no program needs so many in one function, and the stack isn't endless
        if self.alone.is_short(self.inst, e.id) && self.stack_size < 1000 {
            return self.on_stack(t);
        }
        let make = self.new_thing(t);
        self.hold(&Ty::Thing(t), &make)
    }
    fn new_thing(&self, t: usize) -> String {
        let atomic = !self.c.things[t].fields.iter().any(|f| is_ptr(&self.c.ty(&f.1)));
        format!("gc_alloc(sizeof(struct Thing{t}), {})", atomic as u8)
    }

    // -------------------------------------------------------------- constants

    fn text(&mut self, s: &str) -> String {
        if let Some(n) = self.texts.get(s) {
            return format!("(&S{n})");
        }
        let n = self.texts.len();
        self.texts.insert(s.to_string(), n);
        let _ = writeln!(self.text_defs, "static Text S{n} = {{{}, {}, {}, NULL}};", s.len(), s.chars().count(), c_text(s));
        format!("(&S{n})")
    }
    /// The run-time description of a type, for print and ==.
    fn desc(&mut self, t: &Ty) -> String {
        let key = format!("{t:?}");
        match t {
            Ty::Int | Ty::Var(_) => return "(&T_INT)".into(),
            Ty::Dec => return "(&T_DEC)".into(),
            Ty::Bool => return "(&T_BOOL)".into(),
            Ty::Text => return "(&T_TEXT)".into(),
            Ty::Func(_) => return "(&T_FUNC)".into(),
            _ => {}
        }
        if let Some(n) = self.descs.get(&key) {
            return format!("(&D{n})");
        }
        let n = self.descs.len();
        self.descs.insert(key, n);
        let _ = writeln!(self.desc_defs, "static const Type D{n};");
        let def = match t {
            Ty::List(e) => format!(".kind = K_LIST, .a = {}", self.desc(e)),
            Ty::Map(k, v) => format!(".kind = K_MAP, .a = {}, .b = {}", self.desc(k), self.desc(v)),
            Ty::Thing(i) => {
                let info = &self.c.things[*i];
                let types: Vec<String> = info.fields.iter().map(|f| self.desc(&self.c.ty(&f.1))).collect();
                let names: Vec<String> = info.fields.iter().map(|f| format!("\"{}\"", f.0)).collect();
                let offs: Vec<String> = info.fields.iter().map(|f| format!("offsetof(struct Thing{i}, f_{})", f.0)).collect();
                let _ = writeln!(self.desc_defs, "static const char *const D{n}n[] = {{{}}};", [names, vec!["0".into()]].concat().join(", "));
                let _ =
                    writeln!(self.desc_defs, "static const Type *const D{n}t[] = {{{}}};", [types, vec!["0".into()]].concat().join(", "));
                let _ = writeln!(self.desc_defs, "static const uint32_t D{n}o[] = {{{}}};", [offs, vec!["0".into()]].concat().join(", "));
                let _ = writeln!(self.desc_defs, "static void *D{n}f(void) {{ {} }}", {
                    let init = info.init.unwrap();
                    let make = if self.alone.small[*i] { format!("void *p = {}; fn{init}(p);", self.new_thing(*i)) } else { format!("void *p = fn{init}();") };
                    if self.web { web::FRESH } else { "MAKE return p;" }.replace("MAKE", &make)
                });
                format!(
                    ".kind = K_THING, .name = \"{}\", .fields = {}, .names = D{n}n, .types = D{n}t, .offsets = D{n}o, .fresh = D{n}f",
                    info.ast.name.rsplit('.').next().unwrap(),
                    info.fields.len()
                )
            }
            _ => unreachable!(),
        };
        let _ = writeln!(self.desc_defs, "static const Type D{n} = {{{def}}};");
        format!("(&D{n})")
    }

    // -------------------------------------------------------------- lines

    fn block(&mut self, b: &[Stmt]) {
        for s in b {
            self.line("{");
            if self.can_wait && !web::waits(self.c, &self.pausing, self.inst, s) {
                self.can_wait = false;
                self.calm(s);
                self.can_wait = true;
            } else {
                self.stmt(s);
            }
            self.line("}");
        }
    }
    /// A line that can't wait, in a function that can: its loops keep the variables out of the frame, because it is faster.
    fn calm(&mut self, s: &Stmt) {
        if self.jumps || !matches!(s.kind, Do::For(..) | Do::While(..) | Do::Repeat(..)) {
            return self.stmt(s);
        }
        let mut used = vec![];
        walk(std::slice::from_ref(s), &mut |n| {
            if let Node::Expr(Expr { id, .. }) = n {
                if let Some(VarRef::Local(i)) = self.c.insts[self.inst].vars.get(id) {
                    if self.framed.contains(i) && !used.contains(i) {
                        used.push(*i);
                    }
                }
            }
        });
        for i in &used {
            let ty = self.c.ty(&self.c.insts[self.inst].locals[*i].ty);
            self.line(&format!("{}v{i} = F->v{i};", ctype(&ty)));
            self.def(&format!("v{i}"), &ty);
            self.framed.remove(i);
        }
        self.stmt(s);
        for i in used {
            self.line(&format!("F->v{i} = v{i};"));
            self.framed.insert(i);
        }
    }
    /// Before a `return`.
    fn leave_frame(&mut self) {
        if self.can_wait(self.inst) {
            self.line("pause_top = (char *)F;");
        }
    }

    fn var_ref(&self, id: u32, name: &str) -> (String, Ty) {
        let c = self.c;
        match c.insts[self.inst].vars[&id] {
            v @ VarRef::Local(i) => (self.var_place(v), c.ty(&c.insts[self.inst].locals[i].ty)),
            v @ VarRef::Global(i) => (self.var_place(v), c.ty(&c.insts[0].locals[i].ty)),
            VarRef::Field => {
                let t = c.insts[self.inst].thing.unwrap();
                (format!("self->f_{name}"), c.ty(&c.things[t].fields.iter().find(|f| f.0 == name).unwrap().1))
            }
        }
    }

    /// Prepares the object and the index of a target; `place` then gives the C place to write to.
    fn target(&mut self, e: &Expr) -> Target {
        self.owner = None;
        match &e.kind {
            Kind::Name(n) => {
                if self.c.insts[self.inst].vars[&e.id] == VarRef::Field {
                    self.owner = Some("self".into());
                }
                let (p, t) = self.var_ref(e.id, n);
                Target::Place(p, t)
            }
            Kind::Field(o, n) => {
                let ot = self.ty_of(o);
                let v = self.expr(o);
                let Ty::Thing(k) = ot else { unreachable!() };
                let t = self.c.ty(&self.c.things[k].fields.iter().find(|f| f.0 == *n).unwrap().1);
                self.owner = Some(v.clone());
                Target::Place(format!("{v}->f_{n}"), t)
            }
            Kind::Index(o, i) => {
                let ot = self.ty_of(o);
                if let (Some((p, l)), Ty::List(t)) = (self.fast.get(&e.id), &ot) {
                    self.owner = Some(l.clone());
                    return Target::Place(p.clone(), (**t).clone());
                }
                let v = self.expr(o);
                let t = match ot {
                    Ty::List(t) => {
                        let i = self.coerced(i, &Ty::Int);
                        Target::Item(v.clone(), i, *t)
                    }
                    Ty::Map(k, t) => {
                        let i = self.coerced(i, &k);
                        Target::Entry(v.clone(), i, *k, *t)
                    }
                    _ => unreachable!(),
                };
                self.owner = Some(v);
                t
            }
            _ => unreachable!(),
        }
    }
    /// A loop on several cores can only change what it made.
    fn own(&mut self, v: &str, line: u32) {
        if self.in_parallel {
            self.line(&format!("OWN({v}, {line});"));
        }
    }
    fn own_target(&mut self, line: u32) {
        if let Some(v) = self.owner.take() {
            self.own(&v, line);
        }
    }
    fn target_type(t: &Target) -> Ty {
        match t {
            Target::Place(_, t) | Target::Item(_, _, t) | Target::Entry(_, _, _, t) => t.clone(),
        }
    }
    /// Checks an item once, so that reading then writing it costs one check.
    fn pin(&mut self, t: Target, line: u32) -> Target {
        let (p, ty) = match t {
            Target::Item(l, i, ty) => (format!("l{}_at({l}, {i}, {line})", kind_letter(&ty)), ty),
            Target::Entry(m, k, kt, ty) => {
                let p = self.new_tmp();
                self.line(&format!("Val *{p} = map_at({m}, {}, {}, {line});", to_val(&k, &kt), is_text(&kt)));
                return Target::Place(slot_place(&format!("(*{p})"), &ty), ty);
            }
            t => return t,
        };
        let n = self.new_tmp();
        let c = if is_ptr(&ty) { "Ptr ".to_string() } else { ctype(&ty) };
        self.line(&format!("{c}*{n} = {p};"));
        Target::Place(format!("*{n}"), ty)
    }
    /// `x` is what `t` is in the program.
    fn assign(&mut self, x: &Expr, t: &Target, v: &str, line: u32) {
        match t {
            Target::Place(p, _) if self.alone.in_place(self.inst, x) => self.line(&format!("*{p} = *{v};")),
            _ => self.store(t, v, line),
        }
    }
    fn store(&mut self, t: &Target, v: &str, line: u32) {
        let s = match t {
            Target::Place(p, _) if self.tries && self.near.keys().any(|i| *p == format!("s{i}")) => format!("G.v{} = {p} = {v};", &p[1..]),
            Target::Place(p, _) => format!("{p} = {v};"),
            Target::Item(l, i, t) => format!("*l{}_at({l}, {i}, {line}) = {v};", kind_letter(t)),
            Target::Entry(m, k, kt, t) => {
                format!("{} = {v};", slot_place(&format!("(*map_put({m}, {}, {}))", to_val(k, kt), is_text(kt)), t))
            }
        };
        self.line(&s);
        if let Target::Place(p, t) = t {
            if p.starts_with(['v', 's']) && !p.starts_with("self") {
                self.def(p, t);
            }
        }
    }
    fn load(&mut self, t: &Target, line: u32) -> String {
        let (s, ty) = match t {
            Target::Place(p, t) => (p.clone(), t),
            Target::Item(l, i, t) => (format!("*l{}_at({l}, {i}, {line})", kind_letter(t)), t),
            Target::Entry(m, k, kt, t) => (slot(&format!("(*map_at({m}, {}, {}, {line}))", to_val(k, kt), is_text(kt)), t), t),
        };
        self.hold(ty, &s)
    }

    fn stmt(&mut self, s: &Stmt) {
        let before = self.at;
        self.come_from(s.at);
        let mine = if matches!(s.kind, Do::For(..) | Do::While(..) | Do::Repeat(..)) { self.bring_near(s) } else { vec![] };
        self.any_stmt(s);
        for i in mine {
            if let (Some(true), false) = (self.near.remove(&i), self.tries) {
                self.line(&format!("G.v{i} = s{i};"));
            }
            self.now.remove(&if self.inst == 0 { VarRef::Local(i) } else { VarRef::Global(i) });
        }
        self.at = before;
    }
    fn put_back(&mut self) {
        let mut all: Vec<usize> = self.near.iter().filter(|x| *x.1 && !self.tries).map(|x| *x.0).collect();
        all.sort();
        for i in all {
            self.line(&format!("G.v{i} = s{i};"));
        }
    }
    /// See `near`. A loop can do it for the variables that the functions it calls don't use.
    fn bring_near(&mut self, s: &Stmt) -> Vec<usize> {
        let mut found: HashMap<usize, bool> = HashMap::new();
        let mut far: HashSet<usize> = self.near.keys().copied().collect();
        let mut simple = !self.jumps && !self.in_parallel && !self.can_wait;
        let c = self.c;
        let inst = &c.insts[self.inst];
        walk(std::slice::from_ref(s), &mut |n| {
            let mut see = |id: u32, change: bool| {
                if let Some(i) = inst.vars.get(&id).and_then(|v| self.main_var(*v)) {
                    *found.entry(i).or_default() |= change;
                }
            };
            match n {
                Node::Stmt(Stmt { kind: Do::Assign(l, _), .. }) => l.iter().for_each(|t| see(t.id, true)),
                Node::Stmt(Stmt { kind: Do::Change(t, ..), .. }) => see(t.id, true),
                Node::Expr(e) => {
                    see(e.id, false);
                    simple &= !matches!(e.kind, Kind::Parallel(_));
                    for i in inst.called(e.id) {
                        far.extend(&self.uses[i]);
                    }
                }
                _ => {}
            }
        });
        found.retain(|i, _| simple && !far.contains(i));
        let mut all: Vec<usize> = found.keys().copied().collect();
        all.sort();
        for i in &all {
            let ty = c.ty(&c.insts[0].locals[*i].ty);
            self.line(&format!("{}s{i} = G.v{i};", ctype(&ty)));
            self.def(&format!("s{i}"), &ty);
            self.near.insert(*i, found[i]);
        }
        all
    }
    fn any_stmt(&mut self, s: &Stmt) {
        let line = s.at.code();
        match &s.kind {
            Do::Expr(e) => {
                self.any(e);
                let stops = matches!(&e.kind, Kind::Call(n, _) if n == "fail" || n == "quit");
                self.dead |= stops && self.c.insts[self.inst].called(e.id).next().is_none();
            }
            Do::Assign(l, r) if l.len() == 1 => {
                // the value first, then the place
                let vt = self.ty_of(&r[0]);
                let v = self.expr(&r[0]);
                let t = self.target(&l[0]);
                self.own_target(line);
                let v = self.convert(&v, &vt, &Self::target_type(&t), line);
                self.assign(&l[0], &t, &v, line);
                self.set_range(l[0].id, self.range(&r[0]));
            }
            Do::Assign(l, r) => {
                let vals: Vec<(String, Ty)> = r.iter().map(|e| (self.expr(e), self.ty_of(e))).collect();
                for ((x, (v, vt)), e) in l.iter().zip(vals).zip(r) {
                    let t = self.target(x);
                    self.own_target(line);
                    let v = self.convert(&v, &vt, &Self::target_type(&t), line);
                    self.assign(x, &t, &v, line);
                    self.set_range(x.id, self.range(e));
                }
            }
            Do::Change(x, op, e) => {
                let t = self.target(x);
                self.own_target(line);
                let vt = self.ty_of(e);
                let v = self.expr(e);
                let ty = Self::target_type(&t);
                let t = self.pin(t, line);
                let old = self.load(&t, line);
                let was = match &x.kind {
                    Kind::Name(_) => self.var_range(self.c.insts[self.inst].vars[&x.id]),
                    _ => ALL,
                };
                let limits = [was, self.range(e)];
                let (new, nt) = self.math(*op, &old, &ty, &v, &vt, limits, line);
                let new = self.convert(&new, &nt, &ty, line);
                self.store(&t, &new, line);
                let whole = ty == Ty::Int && vt == Ty::Int;
                self.set_range(x.id, if whole { ranges::cut(ranges::math(*op, was, limits[1])) } else { ALL });
            }
            Do::If(c, a, b) => {
                let test = self.expr(c);
                self.line(&format!("if ({test}) {{"));
                let before = self.now.clone();
                self.learn(c, true);
                self.block(a);
                let (after, dead) = (std::mem::replace(&mut self.now, before), std::mem::replace(&mut self.dead, false));
                self.learn(c, false);
                if !b.is_empty() {
                    self.line("} else {");
                    self.block(b);
                }
                self.line("}");
                self.join(after, dead);
            }
            Do::Match(what, cases, other) => self.match_stmt(what, cases, other),
            Do::While(c, b) => {
                self.enter_loop(b, None);
                self.open_loop("for (;;) {");
                let test = self.expr(c);
                self.line(&format!("if (!{test}) break;"));
                self.idle(b);
                let start = self.now.clone();
                self.learn(c, true);
                self.turn(Body::Lines(b));
                self.close_loop();
                self.after_loop(start);
            }
            Do::Repeat(None, b) => {
                self.enter_loop(b, None);
                self.open_loop("for (;;) {");
                self.idle(b);
                let start = self.now.clone();
                self.turn(Body::Lines(b));
                self.close_loop();
                self.after_loop(start);
            }
            Do::Repeat(Some(n), b) => {
                let turns = self.coerced(n, &Ty::Int);
                let k = self.new_tmp();
                self.enter_loop(b, Some(self.range(n).1.max(0) as i128));
                let (new, k) = self.var("int64_t ", &k);
                self.open_loop(&format!("for ({new}{k} = 0; {k} < {turns}; {k}++) {{"));
                let start = self.now.clone();
                self.turn(Body::Lines(b));
                self.close_loop();
                self.after_loop(start);
            }
            Do::For(names, e, b) => self.for_loop(names, e, Body::Lines(b)),
            Do::Return(None) => {
                self.leave_try(true);
                self.put_back();
                self.leave_frame();
                self.line("return;");
                self.dead = true;
            }
            Do::Try(a, name, b) => {
                let y = format!("y{}", self.new_tmp());
                let (label, set, back) = if self.web {
                    (format!("b{y}: ;\n"), format!("TRY_SET({y});\n"), format!("\nTRY_BACK({y});"))
                } else {
                    Default::default()
                };
                self.line(&format!("{label}Try {y};\n{y}.prev = try_top;\n{set}try_top = &{y};\nif (!TRY({y}.jump)) {{"));
                self.around.push(Some(y.clone()));
                // the catch can start after any line of the try
                let mut before = self.now.clone();
                let mut changed = HashMap::new();
                self.growth(a, Some(1), &mut changed);
                before.retain(|i, _| !changed.contains_key(i));
                let above = std::mem::take(&mut self.out);
                self.places.push(vec![]);
                self.block(a);
                let inside = self.places.pop().unwrap();
                let body = std::mem::replace(&mut self.out, above);
                self.out += &Self::go_back(&inside);
                self.out += &body;
                if let Some(p) = self.places.last_mut() {
                    p.extend(inside.into_iter().map(|(n, _)| (n, format!("b{y}"))));
                }
                self.around.pop();
                let (after, dead) = (std::mem::replace(&mut self.now, before), std::mem::replace(&mut self.dead, false));
                self.line(&format!("try_top = {y}.prev;\n}} else {{\ntry_top = {y}.prev;{back}"));
                if let Some((_, id)) = name {
                    self.loop_var(*id, "t_new(try_text, strlen(try_text))", &Ty::Text, line);
                }
                self.block(b);
                self.line("}");
                self.join(after, dead);
            }
            Do::Return(Some(e)) => {
                let ret = self.c.ty(self.c.insts[self.inst].ret.as_ref().unwrap());
                let v = self.coerced(e, &ret);
                self.leave_try(true);
                self.put_back();
                self.leave_frame();
                if self.alone.gives(self.inst) {
                    self.line(&format!("*out = *{v};\nreturn;"));
                } else {
                    self.line(&format!("return {v};"));
                }
                self.dead = true;
            }
            Do::Break | Do::Continue => {
                self.leave_try(false);
                self.line(if matches!(s.kind, Do::Break) { "break;" } else { "continue;" });
                self.dead = true;
            }
            Do::Global(_) | Do::Pass => {}
        }
    }

    /// A loop that only waits for something: the page must get its turn back.
    fn idle(&mut self, b: &[Stmt]) {
        if self.web && web::idle(b) {
            self.call_c(true, "wait_seconds(0)", None);
        }
    }
    /// Numbers and letters written in the program are simple tests, that the C compiler puts together.
    /// For the others, the first value that fits jumps to the lines of its case.
    fn match_stmt(&mut self, what: &Expr, cases: &[Case], other: &Option<Vec<Stmt>>) {
        let t = self.ty_of(what);
        let x = self.expr(what);
        let x = self.hold(&t, &x);
        let values = || cases.iter().enumerate().flat_map(|(i, c)| c.values.iter().map(move |v| (i, v)));
        let text = |v: &Expr| if let Kind::Text(s) = &v.kind { Some(s.clone()) } else { None };
        let byte = self.letter(what).cloned().filter(|_| values().all(|(_, v)| text(v).is_some_and(|s| s.len() == 1 && s.is_ascii())));
        let m = format!("m{}", self.new_tmp());
        let simple: Option<Box<dyn Fn(&Expr) -> String>> = if t == Ty::Int && values().all(|(_, v)| whole(v).is_some()) {
            Some(Box::new(|v| match whole(v).unwrap() {
                (a, z) if a == z => format!("{x} == INT64_C({a})"),
                (a, z) => format!("{x} >= INT64_C({a}) && {x} <= INT64_C({z})"),
            }))
        } else {
            byte.map(|b| Box::new(move |v: &Expr| format!("{b} == {}", text(v).unwrap().as_bytes()[0])) as _)
        };
        if simple.is_none() {
            if t == Ty::Text && values().all(|(_, v)| text(v).is_some()) {
                self.text_match(&x, values().map(|(i, v)| (i, text(v).unwrap())).collect(), &m);
            } else {
                for (i, v) in values() {
                    let test = if let Kind::Range(a, b, _) = &v.kind {
                        let (a, b) = (self.expr(a), self.expr(b));
                        format!("{x} >= {a} && {x} <= {b}")
                    } else {
                        let y = self.expr(v);
                        self.equal(&x, &t, &y)
                    };
                    self.line(&format!("if ({test}) goto {m}_{i};"));
                }
            }
            self.line(&format!("goto {m}_else;"));
        }
        let before = self.now.clone();
        // what is true after the ways already written, and whether they all stop before
        let (mut after, mut dead) = (HashMap::new(), true);
        for (i, c) in cases.iter().enumerate() {
            self.now = before.clone();
            if let (Ty::Int, Some(all)) = (&t, c.values.iter().map(whole).reduce(|a, b| Some(hull(a?, b?))).flatten()) {
                self.compare(what, Op::Ge, all);
                self.compare(what, Op::Le, all);
            }
            match &simple {
                Some(test) => {
                    let tests: Vec<String> = c.values.iter().map(test).collect();
                    self.line(&format!("{} ({}) {{", if i > 0 { "} else if" } else { "if" }, tests.join(" || ")));
                }
                None => self.line(&format!("{m}_{i}: {{")),
            }
            self.block(&c.body);
            if simple.is_none() {
                self.line(&format!("goto {m}_end;\n}}"));
            }
            self.join(after, dead);
            (after, dead) = (std::mem::take(&mut self.now), std::mem::replace(&mut self.dead, false));
        }
        self.now = before;
        self.line(&if simple.is_some() { "} else {".into() } else { format!("{m}_else: {{") });
        if let Some(b) = other {
            self.block(b);
        } else if complete(cases, other) {
            self.line("__builtin_unreachable();");
            self.dead = true;
        }
        self.line(&if simple.is_some() { "}".into() } else { format!("}}\n{m}_end: ;") });
        self.join(after, dead);
    }
    /// Goes to the case of the first text that is equal to `x`: looks at the length first.
    fn text_match(&mut self, x: &str, all: Vec<(usize, String)>, m: &str) {
        let mut sizes: Vec<usize> = all.iter().map(|(_, s)| s.len()).collect();
        sizes.sort();
        sizes.dedup();
        self.line(&format!("switch ({x}->len) {{"));
        for n in sizes {
            self.line(&format!("case {n}:"));
            for (i, s) in all.iter().filter(|(_, s)| s.len() == n) {
                self.line(&format!("if (!memcmp({x}->data, {}, {n})) goto {m}_{i};", c_text(s)));
            }
            self.line("break;");
        }
        self.line("}");
    }

    /// What was true at the start of every turn is true after the loop.
    fn after_loop(&mut self, start: HashMap<VarRef, Range>) {
        self.now = start;
        self.dead = false;
    }
    /// See `jumps`.
    fn keep(&self) -> &'static str {
        if self.jumps {
            "volatile "
        } else {
            ""
        }
    }
    /// Before leaving the `try` blocks up to the nearest loop (or all of them).
    fn leave_try(&mut self, all: bool) {
        let from = if all { 0 } else { self.around.iter().rposition(|a| a.is_none()).map_or(0, |i| i + 1) };
        if let Some(Some(t)) = self.around[from..].iter().find(|a| a.is_some()) {
            let s = format!("try_top = {t}.prev;");
            self.line(&s);
        }
    }
    fn turn(&mut self, b: Body) {
        if self.web {
            self.line("@poll");
        }
        self.around.push(None);
        self.dead = false;
        match b {
            Body::Lines(b) => self.block(b),
            Body::Each(list, t, v, test) => {
                if let Some(test) = test {
                    let c = self.expr(test);
                    self.line(&format!("if (!{c}) continue;"));
                    self.learn(test, true);
                }
                let v = self.coerced(v, t);
                self.line(&format!("l{}_add({list}, {v});", kind_letter(t)));
            }
        }
        self.around.pop();
    }
    fn loop_var(&mut self, id: u32, v: &str, t: &Ty, line: u32) {
        let VarRef::Local(i) = self.c.insts[self.inst].vars[&id] else { unreachable!() };
        if self.can_wait {
            self.framed.insert(i);
        } else {
            self.framed.remove(&i);
        }
        let ty = self.c.ty(&self.c.insts[self.inst].locals[i].ty);
        let v = self.convert(v, t, &ty, line);
        let (new, name) = self.var(&format!("{}{}", ctype(&ty), self.keep()), &format!("v{i}"));
        self.line(&format!("{new}{name} = {v};"));
        self.def(&name, &ty);
        self.set_range(id, ALL);
    }

    fn for_loop(&mut self, names: &[(String, u32)], e: &Expr, b: Body) {
        let line = e.at.code();
        let raw = self.new_tmp();
        let (new, k) = self.var("int64_t ", &raw);
        if let Kind::Range(from, to, step) = &e.kind {
            let step_ty = step.as_ref().map(|s| self.ty_of(s));
            if step_ty == Some(Ty::Dec) {
                let a = self.coerced(from, &Ty::Dec);
                let z = self.coerced(to, &Ty::Dec);
                let s = self.coerced(step.as_ref().unwrap(), &Ty::Dec);
                self.line(&format!("if ({s} == 0) fail({line}, \"step can't be zero\");"));
                let (one, most) = self.var("double ", &format!("n{raw}"));
                self.line(&format!("{one}{most} = floor(({z} - {a}) / {s} + 1e-9);"));
                self.open_loop(&format!("for ({new}{k} = 0; (double){k} <= {most}; {k}++) {{"));
                self.enter_loop(lines(b), None);
                let inside = self.now.clone();
                self.loop_var(names[0].1, &format!("({a} + (double){k} * {s})"), &Ty::Dec, line);
                self.turn(b);
                self.close_loop();
                self.after_loop(inside);
                return;
            }
            let a = self.coerced(from, &Ty::Int);
            let z = self.coerced(to, &Ty::Int);
            let by = step.as_ref().map(|s| (self.coerced(s, &Ty::Int), self.range(s)));
            let (ra, rz) = (self.range(from), self.range(to));
            let start = self.now.clone();
            let mut turns = self.turns(e, &|e| self.range(e));
            // Often one check before the loop replaces all the checks inside.
            let lists = self.safe_lists(names[0].1, b);
            let sums = self.safe_sums(names, b, turns.min(FEW));
            let twice = !lists.is_empty() || !sums.is_empty();
            if twice {
                let mut tests = vec![];
                let mut places = vec![];
                for l in &lists {
                    let (v, x) = self.settle(l.list);
                    tests.push(format!("{v} && {a} >= {} && {z} < {v}->len - {}", -l.low, l.high));
                    places.push((v, x));
                }
                if let Some((s, _)) = &by {
                    tests.push(format!("{s} > 0 && {s} < (1ll << 60) && {z} < (1ll << 60)"));
                }
                if !sums.is_empty() && turns > FEW {
                    tests.push(format!("{a} <= {z} && (uint64_t){z} - (uint64_t){a} < {FEW}"));
                    turns = FEW;
                }
                if lists.is_empty() && by.is_none() && rz.1 == i64::MAX {
                    tests.push(format!("{z} < INT64_MAX"));
                }
                self.sum_tests(&sums, &mut tests);
                self.line(&format!("if ({}) {{", tests.join(" && ")));
                for ((v, x), l) in places.iter().zip(&lists) {
                    let c = if is_ptr(x) { "Ptr ".to_string() } else { ctype(x) };
                    let data = self.new_tmp();
                    let (one, data) = self.var(&format!("{c}*"), &data);
                    self.line(&format!("{one}{data} = {v}->data;"));
                    for (id, add) in &l.uses {
                        // a cast can't be written to, so pointers go through *(T *)&
                        let place = format!("{data}[{k} + {add}]");
                        let place = if is_ptr(x) { format!("(*({}*)&{place})", ctype(x)) } else { place };
                        self.fast.insert(*id, (place, v.clone()));
                    }
                }
                self.enter_loop(lines(b), Some(turns));
                let inside = self.now.clone();
                self.open_loop(&format!("for ({new}{k} = {a}; {k} <= {z}; {k} += {}) {{", by.as_ref().map_or("1", |s| &s.0)));
                self.loop_var(names[0].1, &k, &Ty::Int, line);
                let low = lists.iter().map(|l| -l.low).max().unwrap_or(ALL.0);
                let high = if lists.is_empty() { ALL.1 - 1 } else { ranges::SIZE.1 + (1 << 30) };
                self.set_range(names[0].1, meet(hull(ra, rz), (low, high)));
                self.turn(b);
                self.close_loop();
                self.after_loop(inside);
                for ((v, _), l) in places.iter().zip(&lists) {
                    self.line(&format!("KEEP({v});"));
                    for (id, _) in &l.uses {
                        self.fast.remove(id);
                    }
                }
                self.line("} else {");
            }
            let after = std::mem::replace(&mut self.now, start);
            self.enter_loop(lines(b), Some(self.turns(e, &|e| self.range(e))));
            let inside = self.now.clone();
            match &by {
                None => {
                    if rz.1 == i64::MAX {
                        self.line(&format!("if ({z} == INT64_MAX) fail_big({line});"));
                    }
                    self.open_loop(&format!("for ({new}{k} = {a}; {k} <= {z}; {k}++) {{"));
                }
                Some((s, r)) if r.0 > 0 && rz.1.checked_add(r.1).is_some() => {
                    self.open_loop(&format!("for ({new}{k} = {a}; {k} <= {z}; {k} += {s}) {{"));
                }
                Some((s, r)) if r.1 < 0 && rz.0.checked_add(r.0).is_some() => {
                    self.open_loop(&format!("for ({new}{k} = {a}; {k} >= {z}; {k} += {s}) {{"));
                }
                Some((s, _)) => {
                    self.line(&format!("if ({s} == 0) fail({line}, \"step can't be zero\");"));
                    let over = self.var("int64_t ", &format!("o{raw}")).1;
                    self.open_loop(&format!(
                        "for ({new}{k} = {a}, {over} = 0; !{over} && ({s} > 0 ? {k} <= {z} : {k} >= {z}); {over} = __builtin_add_overflow({k}, {s}, &{k})) {{"
                    ));
                }
            }
            self.loop_var(names[0].1, &k, &Ty::Int, line);
            self.set_range(names[0].1, if by.is_none() { meet(hull(ra, rz), (ALL.0, ALL.1 - 1)) } else { hull(ra, rz) });
            self.turn(b);
            self.close_loop();
            self.after_loop(inside);
            if twice {
                self.line("}");
                self.join(after, false);
            }
            return;
        }
        let t = self.ty_of(e);
        let v = self.expr(e);
        let last = names[names.len() - 1].1;
        if let (Ty::List(x), false) = (&t, self.can_resize(b)) {
            let c = if is_ptr(x) { "Ptr ".to_string() } else { ctype(x) };
            let (one, data) = self.var(&format!("{c}*"), &format!("d{raw}"));
            self.line(&format!("{one}{data} = {v}->data;"));
            let sums = self.safe_sums(names, b, ranges::SIZE.1 as i128);
            let start = self.now.clone();
            if !sums.is_empty() {
                let mut tests = vec![];
                self.sum_tests(&sums, &mut tests);
                self.line(&format!("if ({}) {{", tests.join(" && ")));
                self.over_list(names, x, &raw, &data, &v, b, line);
                self.line("} else {");
            }
            let after = std::mem::replace(&mut self.now, start);
            self.over_list(names, x, &raw, &data, &v, b, line);
            if !sums.is_empty() {
                self.line("}");
                self.join(after, false);
            }
            self.line(&format!("KEEP({v});"));
            return;
        }
        self.enter_loop(lines(b), Some(ranges::SIZE.1 as i128));
        let inside = self.now.clone();
        let n = self.var("int64_t ", &format!("n{raw}")).1;
        match &t {
            Ty::List(x) => {
                self.open_loop(&format!("for ({new}{k} = 0, {n} = {v}->len; {k} < {n} && {k} < {v}->len; {k}++) {{"));
                if names.len() == 2 {
                    self.loop_var(names[0].1, &k, &Ty::Int, line);
                }
                self.loop_var(last, &format!("({}){v}->data[{k}]", ctype(x)), x, line);
            }
            Ty::Text => {
                self.open_loop(&format!("for ({new}{k} = 0, {n} = 0; {n} < {v}->len; {k}++) {{"));
                if names.len() == 2 {
                    self.loop_var(names[0].1, &k, &Ty::Int, line);
                }
                let (one, byte) = self.var("uint8_t ", &format!("b{raw}"));
                self.line(&format!("{one}{byte} = (uint8_t){v}->data[{n}];"));
                self.loop_var(last, &format!("t_next({v}, &{n})"), &Ty::Text, line);
                let mut same = true;
                let vars = &self.c.insts[self.inst].vars;
                walk(lines(b), &mut |n| match n {
                    Node::Stmt(Stmt { kind: Do::Assign(l, _), .. }) => same &= l.iter().all(|t| vars.get(&t.id) != vars.get(&last)),
                    Node::Stmt(Stmt { kind: Do::Change(t, ..), .. }) => same &= vars.get(&t.id) != vars.get(&last),
                    _ => {}
                });
                if same {
                    self.letters.insert(vars[&last], byte);
                }
            }
            Ty::Map(kt, vt) => {
                self.open_loop(&format!("for ({new}{k} = 0, {n} = {v}->used; {k} < {n} && {k} < {v}->used; {k}++) {{"));
                self.line(&format!("if (!{v}->items[{k}].live) continue;"));
                self.loop_var(names[0].1, &slot(&format!("{v}->items[{k}].key"), kt), kt, line);
                if names.len() == 2 {
                    self.loop_var(last, &slot(&format!("{v}->items[{k}].val"), vt), vt, line);
                }
            }
            _ => unreachable!(),
        }
        self.turn(b);
        self.close_loop();
        self.letters.remove(&self.c.insts[self.inst].vars[&last]);
        self.after_loop(inside);
    }
    /// A loop over a list that keeps its size.
    fn over_list(&mut self, names: &[(String, u32)], x: &Ty, raw: &str, data: &str, v: &str, b: Body, line: u32) {
        let (new, k) = self.var("int64_t ", raw);
        let n = self.var("int64_t ", &format!("n{raw}")).1;
        self.enter_loop(lines(b), Some(ranges::SIZE.1 as i128));
        let inside = self.now.clone();
        self.open_loop(&format!("for ({new}{k} = 0, {n} = {v}->len; {k} < {n}; {k}++) {{"));
        if names.len() == 2 {
            self.loop_var(names[0].1, &k, &Ty::Int, line);
        }
        self.loop_var(names[names.len() - 1].1, &format!("({}){data}[{k}]", ctype(x)), x, line);
        self.turn(b);
        self.close_loop();
        self.after_loop(inside);
    }

    // -------------------------------------------------------------- limits of the whole numbers

    /// Of a value that was just written.
    fn range(&self, e: &Expr) -> Range {
        self.seen.get(&e.id).copied().unwrap_or(ALL)
    }
    /// The variable, if only the lines of this function can change it.
    fn own_var(&self, v: VarRef) -> Option<VarRef> {
        let mine = match self.main_var(v) {
            Some(i) => self.near.contains_key(&i),
            None => matches!(v, VarRef::Local(_)),
        };
        Some(v).filter(|_| mine)
    }
    /// The number of a main variable that functions use, so that lives in memory, in `G`.
    fn main_var(&self, v: VarRef) -> Option<usize> {
        match v {
            VarRef::Global(i) => Some(i),
            VarRef::Local(i) if self.inst == 0 && self.c.shared.contains(&i) => Some(i),
            _ => None,
        }
    }
    fn var_place(&self, v: VarRef) -> String {
        match (self.main_var(v), v) {
            (Some(i), _) if self.near.contains_key(&i) => format!("s{i}"),
            (Some(i), _) => format!("G.v{i}"),
            (None, VarRef::Local(i)) if self.framed.contains(&i) => format!("F->v{i}"),
            (None, VarRef::Local(i)) => format!("v{i}"),
            _ => unreachable!(),
        }
    }
    fn var_range(&self, v: VarRef) -> Range {
        let always = self.ranges.var(self.inst, v);
        self.own_var(v).and_then(|i| self.now.get(&i)).map_or(always, |r| meet(always, *r))
    }
    fn set_range(&mut self, id: u32, r: Range) {
        if let Some(i) = self.c.insts[self.inst].vars.get(&id).and_then(|v| self.own_var(*v)) {
            self.now.insert(i, r);
        }
    }
    /// What the test says about the variables, when it is true or when it is false.
    fn learn(&mut self, test: &Expr, yes: bool) {
        match &test.kind {
            Kind::Not(a) => self.learn(a, !yes),
            Kind::And(a, b) if yes => {
                self.learn(a, true);
                self.learn(b, true);
            }
            Kind::Or(a, b) if !yes => {
                self.learn(a, false);
                self.learn(b, false);
            }
            Kind::Bin(op, a, b) if self.ty_of(a) == Ty::Int && self.ty_of(b) == Ty::Int => {
                let op = match (op, yes) {
                    (Op::Lt, false) => Op::Ge,
                    (Op::Le, false) => Op::Gt,
                    (Op::Gt, false) => Op::Le,
                    (Op::Ge, false) => Op::Lt,
                    (Op::Eq, false) => Op::Ne,
                    (Op::Ne, false) => Op::Eq,
                    (op, _) => *op,
                };
                let turned = match op {
                    Op::Lt => Op::Gt,
                    Op::Le => Op::Ge,
                    Op::Gt => Op::Lt,
                    Op::Ge => Op::Le,
                    op => op,
                };
                self.compare(a, op, self.range(b));
                self.compare(b, turned, self.range(a));
            }
            _ => {}
        }
    }
    fn compare(&mut self, x: &Expr, op: Op, (low, high): Range) {
        let Some(v) = self.c.insts[self.inst].vars.get(&x.id).filter(|_| matches!(x.kind, Kind::Name(_))) else { return };
        let old = self.var_range(*v);
        let new = match op {
            Op::Lt => (ALL.0, high.saturating_sub(1)),
            Op::Le => (ALL.0, high),
            Op::Gt => (low.saturating_add(1), ALL.1),
            Op::Ge => (low, ALL.1),
            Op::Eq => (low, high),
            Op::Ne if low == high && low == old.0 && low < old.1 => (low + 1, ALL.1),
            Op::Ne if low == high && low == old.1 && low > old.0 => (ALL.0, low - 1),
            _ => return,
        };
        self.set_range(x.id, meet(old, new));
    }
    /// After two ways that meet again.
    fn join(&mut self, other: HashMap<VarRef, Range>, other_dead: bool) {
        if other_dead {
            return;
        }
        if self.dead {
            self.now = other;
            self.dead = false;
            return;
        }
        self.now = std::mem::take(&mut self.now).into_iter().filter_map(|(i, r)| Some((i, hull(r, *other.get(&i)?)))).collect();
    }
    /// How many turns a loop can make, if there is a limit.
    fn turns(&self, list: &Expr, limits: &dyn Fn(&Expr) -> Range) -> i128 {
        let Kind::Range(a, z, step) = &list.kind else { return ranges::SIZE.1 as i128 };
        if step.as_ref().is_some_and(|s| !self.whole(s)) {
            return FAR; // `0 to 1 step 0.001`
        }
        let (ra, rz) = (limits(a), limits(z));
        let most = ra.1.max(rz.1) as i128 - ra.0.min(rz.0) as i128 + 1;
        // `max(x - 1, 0) to min(x + 1, n)` makes 3 turns at most, whatever x is
        let vars = &self.c.insts[self.inst].vars;
        let own = |x: Option<u32>| x.and_then(|x| vars.get(&x)).and_then(|v| self.own_var(*v));
        let near = |a: &Expr, z: &Expr| match (around(a), around(z)) {
            (Some((x, i)), Some((y, j))) if own(x).is_some() && own(x) == own(y) => Some((j as i128 - i as i128 + 1).max(0)),
            _ => None,
        };
        let (starts, ends) = (self.parts(a, "max"), self.parts(z, "min"));
        let close = starts.iter().flat_map(|a| ends.iter().filter_map(move |z| near(a, z))).min();
        close.filter(|_| step.is_none() && self.whole(a) && self.whole(z)).map_or(most, |c| c.min(most))
    }
    /// What is inside `max(...)` or `min(...)`, or the value itself.
    fn parts<'b>(&self, e: &'b Expr, name: &str) -> Vec<&'b Expr> {
        match &e.kind {
            Kind::Call(n, a) if n == name && a.list.len() > 1 && !self.c.insts[self.inst].calls.contains_key(&e.id) => a.list.iter().collect(),
            _ => vec![e],
        }
    }
    fn whole(&self, e: &Expr) -> bool {
        self.c.insts[self.inst].types.get(&e.id).is_some_and(|t| self.c.ty(t) == Ty::Int)
    }
    /// The variables that a loop changes, with what is true for them during the whole loop.
    /// `x += 1` in a loop of 1000 turns adds 1000 at most.
    fn enter_loop(&mut self, body: &[Stmt], turns: Option<i128>) {
        let mut grows = HashMap::new();
        self.growth(body, turns, &mut grows);
        for (i, g) in grows {
            let old = self.var_range(i);
            let always = self.ranges.var(self.inst, i);
            let low = g.map_or(always.0 as i128, |g| old.0 as i128 + g.0);
            let high = g.map_or(always.1 as i128, |g| old.1 as i128 + g.1);
            let ok = |x: i128, other: i64| i64::try_from(x).unwrap_or(other);
            self.now.insert(i, meet(always, (ok(low, ALL.0), ok(high, ALL.1))));
        }
        self.dead = false;
    }
    /// For each variable changed by these lines: how far it goes down and up in `turns` turns.
    /// None when it gets any other value.
    fn growth(&self, body: &[Stmt], turns: Option<i128>, grows: &mut HashMap<VarRef, Option<(i128, i128)>>) {
        let vars = &self.c.insts[self.inst].vars;
        let times = |n: i128| n.saturating_mul(turns.unwrap_or(FAR)).clamp(-FAR, FAR);
        let own = |id: u32| vars.get(&id).and_then(|v| self.own_var(*v));
        let mut add = |i: VarRef, g: Option<(i128, i128)>| {
            let old = grows.entry(i).or_insert(Some((0, 0)));
            *old = old.zip(g).map(|(a, b)| (a.0 + b.0, a.1 + b.1));
        };
        for s in body {
            let mut change = |t: &Expr, op, e: &Expr| {
                let Some(i) = own(t.id) else { return };
                let step = ranges::step(t, op, e, vars).filter(|s| self.ty_of(s.0) == Ty::Int);
                add(
                    i,
                    step.map(|(e, minus)| {
                        let (a, z) = self.ranges.of(self.c, self.inst, e);
                        let (a, z) = if minus { (-(z as i128), -(a as i128)) } else { (a as i128, z as i128) };
                        (times(a.min(0)), times(z.max(0)))
                    }),
                );
            };
            let mut inner = HashMap::new();
            match &s.kind {
                Do::Assign(l, r) => l.iter().zip(r).for_each(|(t, e)| change(t, None, e)),
                Do::Change(t, op, e) => change(t, Some(*op), e),
                Do::If(_, a, b) | Do::Try(a, _, b) => {
                    self.growth(a, Some(1), &mut inner);
                    self.growth(b, Some(1), &mut inner);
                }
                Do::Match(_, cases, other) => cases.iter().map(|c| &c.body).chain(other).for_each(|b| self.growth(b, Some(1), &mut inner)),
                Do::While(_, b) | Do::Repeat(None, b) => self.growth(b, None, &mut inner),
                Do::Repeat(Some(n), b) => self.growth(b, Some(self.ranges.of(self.c, self.inst, n).1.max(0) as i128), &mut inner),
                Do::For(names, list, b) => {
                    let n = self.turns(list, &|e| self.ranges.of(self.c, self.inst, e));
                    self.growth(b, Some(n), &mut inner);
                    names.iter().filter_map(|n| own(n.1)).for_each(|i| add(i, None));
                }
                _ => {}
            }
            for (i, g) in inner {
                add(i, g.map(|g| (times(g.0), times(g.1))));
            }
        }
    }

    // -------------------------------------------------------------- list[i] without checks

    /// Could these lines change the size of a list, or put another one in its place?
    fn can_resize(&self, b: Body) -> bool {
        let mut yes = false;
        let mut look = |n: Node| match n {
            Node::Expr(e) => {
                yes |= matches!(&e.kind, Kind::Method(_, m, _) if RESIZE.contains(&m.as_str())) && !self.c.insts[self.inst].calls.contains_key(&e.id);
                yes |= self.c.insts[self.inst].called(e.id).any(|i| self.movers.contains(&i));
            }
            Node::Stmt(_) => {}
        };
        match b {
            Body::Lines(b) => walk(b, &mut look),
            Body::Each(_, _, v, test) => {
                walk_expr(v, &mut look);
                if let Some(t) = test {
                    walk_expr(t, &mut look);
                }
            }
        }
        yes
    }

    /// The numbers that only grow by small steps in a loop without another loop inside. If they
    /// are not huge before it, they need no check inside.
    fn safe_sums(&self, names: &[(String, u32)], body: Body, turns: i128) -> Vec<VarRef> {
        let b = lines(body);
        let mut simple = !self.can_resize(body);
        walk(b, &mut |n| match n {
            Node::Stmt(s) => simple &= !matches!(s.kind, Do::For(..) | Do::While(..) | Do::Repeat(..) | Do::Try(..)),
            Node::Expr(e) => simple &= !matches!(e.kind, Kind::Each(..)) && self.c.insts[self.inst].called(e.id).next().is_none(),
        });
        if !simple {
            return vec![];
        }
        let mut grows = HashMap::new();
        self.growth(b, Some(turns), &mut grows);
        grows.retain(|v, _| names.iter().all(|n| self.c.insts[self.inst].vars[&n.1] != *v)); // set again at each turn
        let unsure = |i: VarRef, g: (i128, i128)| {
            let old = self.var_range(i);
            let far = g.1 - g.0;
            far > 0 && far <= HUGE as i128 / 2 && !ranges::fits((old.0 as i128 + g.0, old.1 as i128 + g.1))
        };
        let mut v: Vec<VarRef> = grows.into_iter().filter(|(i, g)| g.is_some_and(|g| unsure(*i, g))).map(|x| x.0).collect();
        v.sort_by_key(|v| self.var_place(*v));
        v
    }
    /// The tests to write before the loop. After them, the numbers are known not to be huge.
    fn sum_tests(&mut self, sums: &[VarRef], tests: &mut Vec<String>) {
        for i in sums {
            let v = self.var_place(*i);
            tests.push(format!("{v} > -{HUGE} && {v} < {HUGE}"));
            let r = self.var_range(*i);
            self.now.insert(*i, meet(r, (-HUGE, HUGE)));
        }
    }

    /// The lists used as `list[i]`, `list[i + 1]`... in a loop over `i`, if nothing in it
    /// can change these lists, their size, or `i`. Also `lines[y][i]` and `thing.list[i]`.
    fn safe_lists<'b>(&self, loop_id: u32, body: Body<'b>) -> Vec<SafeList<'b>> {
        let Body::Lines(b) = body else { return vec![] };
        let vars = &self.c.insts[self.inst].vars;
        let i = vars[&loop_id];
        if self.can_resize(body) {
            return vec![];
        }
        let mut still = Still { vars, written: vec![], fields: vec![], lists: true };
        let mut found: Vec<SafeList> = vec![];
        let mut loops = false;
        walk(b, &mut |n| match n {
            Node::Stmt(s) => {
                let mut change = |t: &Expr| match &t.kind {
                    Kind::Name(n) => {
                        still.written.push(vars[&t.id]);
                        still.fields.push(n.clone());
                    }
                    Kind::Field(_, n) => still.fields.push(n.clone()),
                    _ => still.lists &= !matches!(self.ty_of(t), Ty::List(_) | Ty::Thing(_)),
                };
                match &s.kind {
                    Do::Assign(l, _) => l.iter().for_each(change),
                    Do::Change(t, ..) => change(t),
                    Do::For(..) | Do::While(..) | Do::Repeat(..) => loops = true,
                    _ => {}
                }
            }
            Node::Expr(e) => {
                loops |= matches!(e.kind, Kind::Each(..));
                still.lists &= !matches!(&e.kind, Kind::Method(_, m, _) if MOVE.contains(&m.as_str()));
                let Kind::Index(l, x) = &e.kind else { return };
                let Some((Some(id), add)) = around(x) else { return };
                if vars.get(&id) != Some(&i) || add.unsigned_abs() > 1 << 30 || !matches!(self.ty_of(l), Ty::List(_)) {
                    return;
                }
                match found.iter_mut().find(|f| still.same(f.list, l)) {
                    Some(f) => {
                        f.low = f.low.min(add);
                        f.high = f.high.max(add);
                        f.uses.push((e.id, add));
                    }
                    None => found.push(SafeList { list: l, low: add, high: add, uses: vec![(e.id, add)] }),
                }
            }
        });
        if loops || still.written.contains(&i) {
            return vec![];
        }
        still.written.push(i);
        found.retain(|f| self.is_still(f.list, &still));
        found
    }
    /// Is this list the same during the whole loop?
    fn is_still(&self, e: &Expr, s: &Still) -> bool {
        match &e.kind {
            Kind::Name(n) if s.vars.get(&e.id) == Some(&VarRef::Field) => !s.fields.contains(n),
            Kind::Name(_) => s.keeps(e.id),
            Kind::SelfRef => true,
            Kind::Field(o, n) => matches!(self.ty_of(o), Ty::Thing(_)) && !s.fields.contains(n) && self.is_still(o, s),
            Kind::Index(l, i) => {
                let simple = around(i).is_some_and(|(x, add)| add.unsigned_abs() < 1 << 30 && x.is_none_or(|x| s.keeps(x)));
                s.lists && simple && self.whole(i) && matches!(self.ty_of(l), Ty::List(_)) && self.is_still(l, s)
            }
            _ => false,
        }
    }
    /// Finds such a list before the loop: a C variable that is NULL if it isn't there.
    fn settle(&mut self, e: &Expr) -> (String, Ty) {
        let t = self.ty_of(e);
        let v = match &e.kind {
            Kind::Field(o, n) => {
                let o = self.settle(o).0;
                format!("{o} ? {o}->f_{n} : NULL")
            }
            Kind::Index(l, i) => {
                let l = self.settle(l).0;
                // no error here: the loop may never use it
                let (i, add) = match &i.kind {
                    Kind::Bin(op, a, b) => match (&a.kind, &b.kind) {
                        (_, Kind::Int(n)) => (self.expr(a), if *op == Op::Sub { -*n } else { *n }),
                        (Kind::Int(n), _) => (self.expr(b), *n),
                        _ => unreachable!(),
                    },
                    _ => (self.expr(i), 0),
                };
                let i = self.hold(&Ty::Int, &format!("(int64_t)((uint64_t){i} + (uint64_t){add})"));
                format!("{l} && (uint64_t){i} < (uint64_t){l}->len ? {l}->data[{i}] : NULL")
            }
            _ => self.expr(e),
        };
        let v = self.hold(&t, &v);
        (v, if let Ty::List(x) = t { *x } else { t })
    }

    // -------------------------------------------------------------- values

    fn convert(&mut self, v: &str, from: &Ty, to: &Ty, line: u32) -> String {
        match (from, to) {
            (Ty::Int, Ty::Dec) => format!("(double){v}"),
            (Ty::Dec, Ty::Int) => format!("to_whole({v}, {line})"),
            (a, b) if ctype(a) != ctype(b) => format!("({}){v}", ctype(b)),
            _ => v.to_string(),
        }
    }
    fn coerced(&mut self, e: &Expr, to: &Ty) -> String {
        let from = self.ty_of(e);
        let v = self.expr(e);
        if from == *to {
            return v;
        }
        let v = self.convert(&v, &from, to, e.at.code());
        self.hold(to, &v)
    }
    fn to_text(&mut self, v: &str, t: &Ty) -> String {
        let s = match t {
            Ty::Text => return v.to_string(),
            Ty::Int | Ty::Var(_) => format!("t_from_int({v})"),
            Ty::Dec => format!("t_from_dec({v})"),
            Ty::Bool => format!("t_from_bool({v})"),
            _ => format!("t_from_any({v}, {})", self.desc(t)),
        };
        self.hold(&Ty::Text, &s)
    }
    fn show(&mut self, v: &str, t: &Ty) {
        let s = match t {
            Ty::Text => format!("out_text({v});"),
            Ty::Int | Ty::Var(_) => format!("out_int({v});"),
            Ty::Dec => format!("out_dec({v});"),
            Ty::Bool => format!("out_text(t_from_bool({v}));"),
            _ => format!("out_any({v}, {});", self.desc(t)),
        };
        self.line(&s);
    }
    fn math(&mut self, op: Op, a: &str, at: &Ty, b: &str, bt: &Ty, limits: [Range; 2], line: u32) -> (String, Ty) {
        let (s, t) = match (op, at, bt) {
            (Op::Add, Ty::Text, _) | (Op::Add, _, Ty::Text) => {
                let (x, y) = (self.to_text(a, at), self.to_text(b, bt));
                (format!("t_concat({x}, {y})"), Ty::Text)
            }
            (Op::Add, Ty::List(x), _) => (format!("l{}_concat({a}, {b})", kind_letter(x)), at.clone()),
            (Op::Mul, Ty::Text | Ty::List(_), _) => {
                let n = self.convert(b, bt, &Ty::Int, line);
                let f = if let Ty::List(x) = at { format!("l{}_repeat", kind_letter(x)) } else { "t_repeat".into() };
                (format!("{f}({a}, {n})"), at.clone())
            }
            (Op::Div, ..) => (format!("f_div((double){a}, (double){b}, {line})"), Ty::Dec),
            (_, Ty::Int, Ty::Int) => {
                let [x, y] = limits;
                let sure = ranges::fits(ranges::math(op, x, y));
                let positive = x.0 >= 0 && y.0 >= 0;
                let s = match op {
                    Op::Add if sure => format!("{a} + {b}"),
                    Op::Sub if sure => format!("{a} - {b}"),
                    Op::Mul if sure => format!("{a} * {b}"),
                    Op::Add => format!("i_add({a}, {b}, {line})"),
                    Op::Sub => format!("i_sub({a}, {b}, {line})"),
                    Op::Mul => format!("i_mul({a}, {b}, {line})"),
                    Op::IDiv if positive && y.0 > 0 => format!("{a} / {b}"),
                    Op::Mod if positive && y.0 > 0 => format!("{a} % {b}"),
                    Op::IDiv if positive => format!("i_div_up({a}, {b}, {line})"),
                    Op::Mod if positive => format!("i_mod_up({a}, {b}, {line})"),
                    Op::IDiv => format!("i_div({a}, {b}, {line})"),
                    Op::Mod => format!("i_mod({a}, {b}, {line})"),
                    _ => format!("i_pow({a}, {b}, {line})"),
                };
                (s, Ty::Int)
            }
            _ => {
                let (x, y) = (format!("(double){a}"), format!("(double){b}"));
                let s = match op {
                    Op::Add => format!("{x} + {y}"),
                    Op::Sub => format!("{x} - {y}"),
                    Op::Mul => format!("{x} * {y}"),
                    Op::IDiv => format!("f_idiv({x}, {y}, {line})"),
                    Op::Mod => format!("f_mod({x}, {y}, {line})"),
                    _ if b == "INT64_C(2)" => format!("{x} * {x}"),
                    _ => format!("pow({x}, {y})"),
                };
                (s, Ty::Dec)
            }
        };
        (self.hold(&t, &s), t)
    }

    fn expr(&mut self, e: &Expr) -> String {
        self.any(e).expect("a value")
    }

    fn any(&mut self, e: &Expr) -> Option<String> {
        let v = self.any_value(e);
        let r = ranges::value(self.c, self.inst, e, &mut |e| self.range(e), &|v| self.var_range(v), &|i| self.ranges.result(i));
        self.seen.insert(e.id, r);
        v
    }
    fn any_value(&mut self, e: &Expr) -> Option<String> {
        let line = e.at.code();
        Some(match &e.kind {
            Kind::Int(v) => format!("INT64_C({v})"),
            Kind::Dec(v) => format!("{v:e}"),
            Kind::Bool(v) => (*v as u8).to_string(),
            Kind::Text(s) => self.text(s),
            Kind::Interp(parts) => {
                let vals: Vec<String> = parts
                    .iter()
                    .map(|p| {
                        let t = self.ty_of(p);
                        let v = self.expr(p);
                        self.to_text(&v, &t)
                    })
                    .collect();
                if vals.len() == 1 {
                    return vals.into_iter().next();
                }
                let a = self.new_tmp();
                self.line(&format!("Text *{a}[] = {{{}}};", vals.join(", ")));
                self.hold(&Ty::Text, &format!("t_build({}, {a})", vals.len()))
            }
            Kind::Name(n) if !self.c.insts[self.inst].vars.contains_key(&e.id) => {
                if let Ty::Func(f) = self.ty_of(e) {
                    return Some(self.fun(&f[0], "self"));
                }
                debug_assert_eq!(n, "pi");
                "3.141592653589793".into()
            }
            Kind::Name(n) => {
                let (p, t) = self.var_ref(e.id, n);
                self.hold(&t, &p)
            }
            Kind::SelfRef => "self".into(),
            Kind::List(items) => {
                let t = self.ty_of(e);
                let Ty::List(x) = &t else { unreachable!() };
                let vals: Vec<String> = items.iter().map(|i| self.coerced(i, x)).collect();
                let l = self.hold(&t, &format!("l{}_new({})", kind_letter(x), items.len()));
                for (i, v) in vals.iter().enumerate() {
                    self.line(&format!("{l}->data[{i}] = {v};"));
                }
                if !vals.is_empty() {
                    self.line(&format!("{l}->len = {};", vals.len()));
                }
                l
            }
            Kind::Each(v, names, list, test) => {
                let t = self.ty_of(e);
                let Ty::List(x) = &t else { unreachable!() };
                let r = self.hold(&t, &format!("l{}_new(0)", kind_letter(x)));
                self.line("{");
                self.for_loop(names, list, Body::Each(&r, x, v, test.as_deref()));
                self.line("}");
                r
            }
            Kind::Parallel(each) => self.parallel(each),
            Kind::Pick(test, a, b) => {
                let t = self.ty_of(e);
                let c = self.expr(test);
                let r = self.new_tmp();
                let (new, r) = self.var(&ctype(&t), &r);
                self.line(&if new.is_empty() { format!("if ({c}) {{") } else { format!("{new}{r};\nif ({c}) {{") });
                let before = self.now.clone();
                self.learn(test, true);
                let v = self.coerced(a, &t);
                self.line(&format!("{r} = {v};"));
                self.def(&r, &t);
                self.line("} else {");
                self.now = before.clone();
                self.learn(test, false);
                let v = self.coerced(b, &t);
                self.now = before;
                self.line(&format!("{r} = {v};"));
                self.def(&r, &t);
                self.line("}");
                r
            }
            Kind::Map(items) => {
                let t = self.ty_of(e);
                let Ty::Map(k, v) = &t else { unreachable!() };
                let m = self.hold(&t, &format!("map_new({})", (!is_ptr(k) && !is_ptr(v)) as u8));
                for (a, b) in items {
                    let a = self.coerced(a, k);
                    let b = self.coerced(b, v);
                    self.store(&Target::Entry(m.clone(), a, (**k).clone(), (**v).clone()), &b, line);
                }
                m
            }
            Kind::Neg(a) => {
                let t = self.ty_of(a);
                if let Kind::Int(v) = a.kind {
                    return Some(format!("INT64_C(-{v})"));
                }
                let v = self.expr(a);
                let s = if t == Ty::Dec { format!("-({v})") } else if self.range(a).0 > ALL.0 { format!("-{v}") } else { format!("i_sub(0, {v}, {line})") };
                self.hold(&t, &s)
            }
            Kind::Not(a) => {
                let v = self.expr(a);
                self.hold(&Ty::Bool, &format!("!{v}"))
            }
            Kind::And(a, b) | Kind::Or(a, b) => {
                let and = matches!(e.kind, Kind::And(..));
                let v = self.expr(a);
                let r = self.hold(&Ty::Bool, &v);
                self.line(&format!("if ({}{r}) {{", if and { "" } else { "!" }));
                let before = self.now.clone();
                self.learn(a, and);
                let w = self.expr(b);
                self.now = before;
                self.line(&format!("{r} = {w};\n}}"));
                r
            }
            Kind::In(a, b) => {
                let at = self.ty_of(a);
                if let (Some(c), Kind::Text(s)) = (self.letter(a), &b.kind) {
                    if s.is_ascii() {
                        return Some(self.hold(&Ty::Bool, &format!("memchr({}, {c}, {}) != NULL", c_text(s), s.len())));
                    }
                }
                let x = self.expr(a);
                if let Kind::Range(p, q, _) = &b.kind {
                    let p = self.expr(p);
                    let q = self.expr(q);
                    return Some(self.hold(&Ty::Bool, &format!("{x} >= {p} && {x} <= {q}")));
                }
                let bt = self.ty_of(b);
                let l = self.expr(b);
                let s = match &bt {
                    Ty::Text => match &b.kind {
                        Kind::Text(s) => format!("t_in({x}, {l}, {}, {})", c_text(s), s.len()),
                        _ => format!("t_has({l}, {x})"),
                    },
                    Ty::List(t) => {
                        let x = self.convert(&x, &at, t, line);
                        format!("l{}_find({l}, {x}, {}) >= 0", kind_letter(t), self.desc(t))
                    }
                    Ty::Map(k, _) => {
                        let x = self.convert(&x, &at, k, line);
                        format!("map_look({l}, {}, {}) != NULL", to_val(&x, k), is_text(k))
                    }
                    _ => unreachable!(),
                };
                self.hold(&Ty::Bool, &s)
            }
            Kind::Bin(op, a, b) => {
                let (at, bt) = (self.ty_of(a), self.ty_of(b));
                if let Some(s) = self.compare_letter(*op, a, b, line) {
                    return Some(self.hold(&Ty::Bool, &s));
                }
                let x = self.expr(a);
                let y = self.expr(b);
                let c = match op {
                    Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => sign(*op),
                    _ => return Some(self.math(*op, &x, &at, &y, &bt, [self.range(a), self.range(b)], line).0),
                };
                let not = if *op == Op::Ne { "!" } else { "" };
                let equal = matches!(op, Op::Eq | Op::Ne);
                let s = match (&at, &a.kind, &b.kind) {
                    // most often a text is compared with one written in the program
                    (Ty::Text, _, Kind::Text(s)) if equal => format!("{not}t_is({x}, {}, {})", c_text(s), s.len()),
                    (Ty::Text, Kind::Text(s), _) if equal => format!("{not}t_is({y}, {}, {})", c_text(s), s.len()),
                    (Ty::Text, _, Kind::Text(s)) if s.len() == 1 => format!("t_cmp_letter({x}, {}) {c} 0", s.as_bytes()[0]),
                    (Ty::Text, Kind::Text(s), _) if s.len() == 1 => format!("0 {c} t_cmp_letter({y}, {})", s.as_bytes()[0]),
                    (Ty::Text, ..) if equal => format!("{not}t_eq({x}, {y})"),
                    (Ty::Text, ..) => format!("t_cmp({x}, {y}) {c} 0"),
                    (Ty::List(_) | Ty::Map(..) | Ty::Func(_), ..) => format!("{not}{}", self.equal(&x, &at, &y)),
                    _ => format!("{x} {c} {y}"),
                };
                self.hold(&Ty::Bool, &s)
            }
            Kind::Range(a, b, step) => {
                let t = self.ty_of(e);
                let a = self.coerced(a, &Ty::Int);
                let b = self.coerced(b, &Ty::Int);
                let s = step.as_ref().map_or("1".into(), |s| self.coerced(s, &Ty::Int));
                let l = self.hold(&Ty::List(Box::new(Ty::Int)), &format!("range_list({a}, {b}, {s}, {line})"));
                if t == Ty::List(Box::new(Ty::Dec)) {
                    // this list also receives decimals later
                    let r = self.hold(&t, &format!("lF_new({l}->len)"));
                    self.line(&format!("for (int64_t i = 0; i < {l}->len; i++) lF_add({r}, (double){l}->data[i]);"));
                    return Some(r);
                }
                l
            }
            Kind::Index(o, i) => {
                let ot = self.ty_of(o);
                if let Kind::Range(a, b, _) = &i.kind {
                    let v = self.expr(o);
                    let a = self.coerced(a, &Ty::Int);
                    let b = self.coerced(b, &Ty::Int);
                    let f = if let Ty::List(x) = &ot { format!("l{}_slice", kind_letter(x)) } else { "t_slice".into() };
                    return Some(self.hold(&ot, &format!("{f}({v}, {a}, {b})")));
                }
                if ot == Ty::Text {
                    let v = self.expr(o);
                    let i = self.coerced(i, &Ty::Int);
                    return Some(self.hold(&Ty::Text, &format!("t_at({v}, {i}, {line})")));
                }
                let t = self.target(e);
                self.load(&t, line)
            }
            Kind::Field(o, n) => {
                let ot = self.ty_of(o);
                let v = self.expr(o);
                if let Ty::Thing(k) = ot {
                    let t = self.ty_of(e);
                    if let (Ty::Func(f), false) = (&t, self.c.things[k].fields.iter().any(|f| f.0 == *n)) {
                        return Some(self.fun(&f[0], &v));
                    }
                    return Some(self.hold(&t, &format!("{v}->f_{n}")));
                }
                self.length(&v, &ot)
            }
            Kind::Call(n, a) => return self.call(e, n, a),
            Kind::Method(o, n, a) => {
                let ot = self.ty_of(o);
                let v = self.expr(o);
                if let Some(&i) = self.c.insts[self.inst].calls.get(&e.id) {
                    return self.call_inst(i, Some(v), n, a, e);
                }
                if let Ty::Thing(_) = ot {
                    let f = self.hold(&Ty::Func(vec![]), &format!("{v}->f_{n}"));
                    return self.call_value(e, &f, a);
                }
                return self.method(e, &v, &ot, n, a);
            }
            Kind::CallIt(f, a) => {
                let f = self.expr(f);
                return self.call_value(e, &f, a);
            }
        })
    }

    /// Two values of the same kind.
    fn equal(&mut self, x: &str, t: &Ty, y: &str) -> String {
        match t {
            Ty::Text => format!("t_eq({x}, {y})"),
            Ty::Func(_) => format!("fn_eq({x}, {y})"),
            Ty::List(_) | Ty::Map(..) => {
                let p = self.new_tmp();
                self.line(&format!("void *{p}[2] = {{{x}, {y}}};"));
                let d = self.desc(t);
                format!("slot_eq(&{p}[0], &{p}[1], {d}, 0)")
            }
            _ => format!("{x} == {y}"),
        }
    }
    /// See `letters`.
    fn letter(&self, e: &Expr) -> Option<&String> {
        self.letters.get(self.c.insts[self.inst].vars.get(&e.id).filter(|_| matches!(e.kind, Kind::Name(_)))?)
    }
    /// `c == "+"` in `for c in text`, and `text[i] == "+"`: only one byte to compare.
    fn compare_letter(&mut self, op: Op, a: &Expr, b: &Expr, line: u32) -> Option<String> {
        let one = |e: &Expr| if let Kind::Text(s) = &e.kind { Some(s.as_bytes()[0]).filter(|b| s.len() == 1 && *b < 128) } else { None };
        if !matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
            return None;
        }
        let (e, byte, first) = match (&a.kind, &b.kind) {
            (_, Kind::Text(s)) if s.len() == 1 => (a, one(b)?, true),
            (Kind::Text(s), _) if s.len() == 1 => (b, one(a)?, false),
            _ => return None,
        };
        let v = match &e.kind {
            Kind::Name(_) => format!("(int){} - {byte}", self.letter(e)?),
            Kind::Index(t, i) if self.ty_of(t) == Ty::Text && !matches!(i.kind, Kind::Range(..)) => {
                let t = self.expr(t);
                let i = self.coerced(i, &Ty::Int);
                format!("t_at_cmp({t}, {i}, {byte}, {line})")
            }
            _ => return None,
        };
        Some(if first { format!("{v} {} 0", sign(op)) } else { format!("0 {} {v}", sign(op)) })
    }

    /// The turns become a C function of their own, that every core calls for a part of the list.
    fn parallel(&mut self, e: &Expr) -> String {
        let Kind::Each(value, names, list, test) = &e.kind else { unreachable!() };
        let line = e.at.code();
        self.loops += 1;
        let n = self.loops;
        let t = self.ty_of(e);
        let Ty::List(x) = &t else { unreachable!() };
        // what the loop goes over: where it starts, and how many turns
        let mut seen: Vec<(String, String, String)> = vec![]; // C type, name inside, value outside
        let (source, count, item, item_ty);
        if let Kind::Range(a, z, step) = &list.kind {
            let dec = step.as_ref().is_some_and(|s| self.ty_of(s) == Ty::Dec);
            item_ty = if dec { Ty::Dec } else { Ty::Int };
            let a = self.coerced(a, &item_ty);
            let z = self.coerced(z, &item_ty);
            let s = step.as_ref().map_or(if dec { "1.0".into() } else { "INT64_C(1)".into() }, |s| self.coerced(s, &item_ty));
            count = self.hold(&Ty::Int, &format!("range_count_{}({a}, {z}, {s}, {line})", kind_letter(&item_ty)));
            seen.push((ctype(&item_ty), "a".into(), a));
            seen.push((ctype(&item_ty), "s".into(), s));
            source = "NULL".to_string();
            item = format!("(a + ({})k * s)", ctype(&item_ty).trim());
        } else {
            let lt = self.ty_of(list);
            let Ty::List(y) = &lt else { unreachable!() };
            source = self.expr(list);
            count = self.hold(&Ty::Int, &format!("{source}->len"));
            item = format!("({})source->data[k]", ctype(y));
            seen.push((ctype(&lt), "source".into(), source.clone()));
            item_ty = (**y).clone();
        }
        // the variables that it reads
        let c = self.c;
        let inst = &c.insts[self.inst];
        let mut inner: Vec<VarRef> = names.iter().map(|n| inst.vars[&n.1]).collect();
        let mut used = vec![];
        let mut look = |n: Node| {
            if let Node::Expr(e) = n {
                if let Kind::Each(_, names, ..) = &e.kind {
                    inner.extend(names.iter().map(|n| inst.vars[&n.1]));
                }
                if let (Kind::Name(name) | Kind::Call(name, _), Some(v @ VarRef::Local(_))) = (&e.kind, inst.vars.get(&e.id)) {
                    used.push((*v, e.id, name.clone()));
                }
            }
        };
        walk_expr(value, &mut look);
        if let Some(t) = test {
            walk_expr(t, &mut look);
        }
        for (v, id, name) in used {
            let (place, ty) = self.var_ref(id, &name);
            let inside = place.trim_start_matches("F->").to_string();
            if !inner.contains(&v) && !place.starts_with("G.") && !seen.iter().any(|s| s.1 == inside) {
                seen.push((ctype(&ty), inside, place));
            }
        }
        if let (Some(t), Code::Func(_)) = (inst.thing, &inst.code) {
            seen.push((format!("struct Thing{t} *"), "self".into(), "self".into()));
        }

        let outside = std::mem::take(&mut self.out);
        let around = std::mem::take(&mut self.around);
        let fast = std::mem::take(&mut self.fast);
        let letters = std::mem::take(&mut self.letters);
        let (jumps, was) = (std::mem::replace(&mut self.jumps, false), std::mem::replace(&mut self.in_parallel, true));
        let framed = std::mem::take(&mut self.framed);
        let can_wait = std::mem::take(&mut self.can_wait);
        let stack = std::mem::take(&mut self.stack);
        self.line(&format!("static void turns{n}(Job *job, int64_t from, int64_t to, void *mine, int64_t *at) {{"));
        if self.web {
            self.line("@function\n@def mine");
        }
        let top = self.out.len();
        for (ty, name, _) in &seen {
            self.line(&format!("{ty}{name} = ((struct Seen{n} *)job->seen)->{name};"));
            if self.web && ty.ends_with('*') {
                self.line(&format!("@def {name}"));
            }
        }
        self.open_loop("for (int64_t k = from; k < to; k++) {\n*at = k;\nif (k > __atomic_load_n(&job->bad, __ATOMIC_RELAXED)) return;");
        if self.web {
            self.line("@poll");
        }
        if names.len() == 2 {
            self.loop_var(names[0].1, "k", &Ty::Int, line);
        }
        self.loop_var(names[names.len() - 1].1, &item, &item_ty, line);
        if let Some(t) = test {
            let c = self.expr(t);
            self.line(&format!("if (!{c}) continue;\njob->keep[k] = 1;"));
        }
        let v = self.coerced(value, x);
        let place = if is_ptr(x) { "Ptr".to_string() } else { ctype(x) };
        self.line(&format!("(({place} *)job->out)[k] = {v};"));
        if is_ptr(x) {
            self.line(&format!("lP_add(mine, {v});"));
        }
        self.close_loop();
        self.line("}");
        self.open_stack(top);
        self.stack = stack;
        let body = std::mem::replace(&mut self.out, outside);
        self.framed = framed;
        self.can_wait = can_wait;
        self.around = around;
        self.fast = fast;
        self.letters = letters;
        self.jumps = jumps;
        self.in_parallel = was;
        let room: String = seen.iter().map(|(t, n, _)| format!("    {t}{n};\n")).collect();
        let _ = writeln!(self.workers, "struct Seen{n} {{\n{room}}};\n{body}");

        let k = kind_letter(x);
        let vals: Vec<String> = seen.iter().map(|s| s.2.clone()).collect();
        let r = self.hold(&t, &format!("l{k}_new({count})"));
        let j = self.new_tmp();
        self.line(&format!("{r}->len = {count};\nstruct Seen{n} s{j} = {{{}}};", vals.join(", ")));
        self.line(&format!("Job j{j} = {{.run = turns{n}, .seen = &s{j}, .out = (char *){r}->data, .count = {count}, .pointers = {}}};", is_ptr(x) as u8));
        if test.is_some() {
            self.line(&format!("memset(j{j}.keep = gc_alloc((size_t){count} + 1, 1), 0, (size_t){count} + 1);"));
        }
        self.line(&format!("parallel(&j{j}, {});", if is_ptr(x) { "in_parallel ? lP_new(0) : NULL" } else { "NULL" }));
        if test.is_some() {
            self.line(&format!("if (j{j}.bad == INT64_MAX) {{\nint64_t n = 0;\nfor (int64_t i = 0; i < {count}; i++) if (j{j}.keep[i]) {r}->data[n++] = {r}->data[i];\n{r}->len = n;\n}}\nKEEP(j{j}.keep);"));
        }
        self.line(&format!("if (j{j}.bad != INT64_MAX) fail_with(j{j}.bad_line, j{j}.bad_text);\nKEEP({source});"));
        r
    }

    /// Calls the function for each item, then sorts the list with what it gave.
    fn sort_with(&mut self, e: &Expr, v: &str, x: &Ty, f: &Expr) {
        let line = e.at.code();
        let key = self.ty_of(e);
        let k = kind_letter(&key);
        let f = self.expr(f);
        let keys = self.hold(&Ty::List(Box::new(key.clone())), &format!("l{k}_new({v}->len)"));
        // the function can change the list: `sort_with` says it, and nothing is read past the end or without end
        let n = self.length(v, &Ty::List(Box::new(x.clone())));
        let i = self.new_tmp();
        let (new, i) = self.var("int64_t ", &i);
        self.open_loop(&format!("for ({new}{i} = 0; {i} < {n} && {i} < {v}->len; {i}++) {{"));
        if self.web {
            self.line("@poll");
        }
        let item = self.hold(x, &format!("({}){v}->data[{i}]", ctype(x)));
        let args = Args { list: vec![Expr { id: e.id, at: e.at, kind: Kind::SelfRef }], named: vec![] };
        let got = self.call_each(e, &f, &args, &HashMap::from([(e.id, item)])).expect("a value");
        self.line(&format!("l{k}_add({keys}, {got});"));
        self.close_loop();
        let kind = match key {
            Ty::Dec => "K_DEC",
            Ty::Bool => "K_BOOL",
            Ty::Text => "K_TEXT",
            _ => "K_INT",
        };
        self.line(&format!("sort_with({v}, sizeof *{v}->data, {keys}, {kind}, {line});"));
    }

    fn length(&mut self, v: &str, t: &Ty) -> String {
        let s = if *t == Ty::Text { format!("t_len({v})") } else { format!("{v}->len") };
        self.hold(&Ty::Int, &s)
    }

    fn call_inst(&mut self, i: usize, this: Option<String>, n: &str, a: &Args, e: &Expr) -> Option<String> {
        let inst = &self.c.insts[i];
        let Code::Func(f) = &inst.code else { unreachable!() };
        let names: Vec<(&str, bool)> = f.params.iter().map(|p| (p.name.as_str(), p.default.is_some())).collect();
        let vals = match_args(n, &names, a, e.at).unwrap();
        // values are computed in the order they are written
        let mut done: HashMap<u32, String> = HashMap::new();
        for x in a.list.iter().chain(a.named.iter().map(|x| &x.1)) {
            let k = vals.iter().position(|v| v.is_some_and(|v| v.id == x.id)).unwrap();
            let v = self.coerced(x, &self.c.ty(&inst.args[k]));
            done.insert(x.id, v);
        }
        let copy = if i == self.inst && self.copy > 0 { format!("_{}", self.copy) } else { String::new() };
        self.call_with(i, this, a, &done, e, &copy)
    }
    fn fun_number(&mut self, f: &Fun) -> usize {
        self.funs.iter().position(|x| x == f).unwrap_or_else(|| {
            self.funs.push(f.clone());
            self.funs.len() - 1
        })
    }
    /// The C value of a function. `this` is the thing that it is in, if it is in one.
    fn fun(&mut self, f: &Fun, this: &str) -> String {
        let n = self.fun_number(f);
        if f.thing.is_none() {
            return format!("(&N{n})");
        }
        self.hold(&Ty::Func(vec![]), &format!("fn_bind(&N{n}, {this})"))
    }
    /// Calls the function that is in `f`.
    fn call_value(&mut self, e: &Expr, f: &str, a: &Args) -> Option<String> {
        let done = a.list.iter().chain(a.named.iter().map(|x| &x.1)).map(|x| (x.id, self.expr(x))).collect();
        self.call_each(e, f, a, &done)
    }
    /// One function: a normal call. Several: looks which one it is.
    fn call_each(&mut self, e: &Expr, f: &str, a: &Args, done: &HashMap<u32, String>) -> Option<String> {
        let c = self.c;
        let all = &c.insts[self.inst].values[&e.id];
        let this = |x: &Fun| x.thing.map(|t| format!("((struct Thing{t} *){f}->self)"));
        if let [(x, i)] = &all[..] {
            return self.call_with(*i, this(x), a, done, e, "");
        }
        let r = c.insts[self.inst].types.get(&e.id).map(|t| (c.ty(t), self.new_tmp()));
        let r = r.map(|(t, r)| {
            let (new, r) = self.var(&ctype(&t), &r);
            if !new.is_empty() {
                self.line(&format!("{new}{r};"));
            }
            (t, r)
        });
        self.line(&format!("switch ({f}->f) {{"));
        for (x, i) in all {
            let n = self.fun_number(x);
            self.line(&format!("case {n}: {{"));
            let v = self.call_with(*i, this(x), a, done, e, "");
            if let (Some((t, r)), Some(v)) = (&r, v) {
                let from = c.ty(c.insts[*i].ret.as_ref().unwrap());
                let v = self.convert(&v, &from, t, e.at.code());
                self.line(&format!("{r} = {v};"));
                self.def(r, t);
            }
            self.line("break;\n}");
        }
        self.line("default: __builtin_unreachable();\n}");
        r.map(|r| r.1)
    }
    /// `done`: the values, already computed. `copy`: see `copies`.
    fn call_with(&mut self, i: usize, this: Option<String>, a: &Args, done: &HashMap<u32, String>, e: &Expr, copy: &str) -> Option<String> {
        let inst = &self.c.insts[i];
        let Code::Func(f) = &inst.code else { unreachable!() };
        let names: Vec<(&str, bool)> = f.params.iter().map(|p| (p.name.as_str(), p.default.is_some())).collect();
        let vals = match_args(&f.name, &names, a, e.at).unwrap();
        let mut args: Vec<String> = this.into_iter().collect();
        for (k, v) in vals.iter().enumerate() {
            args.push(match v {
                Some(v) => done[&v.id].clone(),
                None => {
                    let t = self.c.ty(&inst.args[k]);
                    match &t {
                        Ty::List(x) => self.hold(&t, &format!("l{}_new(0)", kind_letter(x))),
                        Ty::Map(a, b) => self.hold(&t, &format!("map_new({})", (!is_ptr(a) && !is_ptr(b)) as u8)),
                        _ => self.coerced(f.params[k].default.as_ref().unwrap(), &t),
                    }
                }
            });
        }
        let included = &self.c.program().included;
        if included[f.at.file as usize] && !included[e.at.file as usize] {
            self.line(&format!("at_line = {};", e.at.code())); // where to show the errors
        }
        if self.alone.gives(i) {
            let Ty::Thing(t) = self.c.ty(inst.ret.as_ref().unwrap()) else { unreachable!() };
            args.insert(0, self.room(t, e));
            self.line(&format!("fn{i}{copy}({});", args.join(", ")));
            return Some(args.swap_remove(0));
        }
        let s = format!("fn{i}{copy}({})", args.join(", "));
        self.call_c(self.can_wait(i), &s, inst.ret.as_ref().map(|t| self.c.ty(t)))
    }

    /// Calls a C function that maybe can wait, and gives its value.
    fn call_c(&mut self, waits: bool, s: &str, gives: Option<Ty>) -> Option<String> {
        if !waits {
            if gives.is_none() {
                self.line(&format!("{s};"));
            }
            return gives.map(|t| self.hold(&t, s));
        }
        let Some(t) = gives else {
            self.waiting(&format!("{s};"));
            return None;
        };
        let r = self.new_tmp();
        let (new, r) = self.var(&ctype(&t), &r);
        self.waiting(&format!("{new}{r} = {s};"));
        self.def(&r, &t);
        Some(r)
    }

    fn call(&mut self, e: &Expr, n: &str, a: &Args) -> Option<String> {
        let line = e.at.code();
        if let Some(&i) = self.c.insts[self.inst].calls.get(&e.id) {
            let inst = &self.c.insts[i];
            if let Code::Init = inst.code {
                let t = inst.thing.unwrap();
                let info = &self.c.things[t];
                let names: Vec<(&str, bool)> = info.fields.iter().map(|f| (f.0.as_str(), true)).collect();
                let vals = match_args(n, &names, a, e.at).unwrap();
                let mut sets = vec![];
                for x in a.list.iter().chain(a.named.iter().map(|x| &x.1)) {
                    let k = vals.iter().position(|v| v.is_some_and(|v| v.id == x.id)).unwrap();
                    let v = self.coerced(x, &self.c.ty(&info.fields[k].1));
                    sets.push((k, v));
                }
                let r = if self.alone.small[t] {
                    let r = self.room(t, e);
                    self.call_c(self.can_wait(i), &format!("fn{i}({r})"), None);
                    r
                } else {
                    self.call_c(self.can_wait(i), &format!("fn{i}()"), Some(Ty::Thing(t))).unwrap()
                };
                for (k, v) in sets {
                    let over = if self.alone.can_copy(self.inst, t, k) { "*" } else { "" };
                    self.line(&format!("{over}{r}->f_{} = {over}{v};", names[k].0));
                }
                return Some(r);
            }
            let this = inst.thing.map(|_| "self".to_string());
            return self.call_inst(i, this, n, a, e);
        }
        if self.c.insts[self.inst].values.contains_key(&e.id) {
            let (place, t) = self.var_ref(e.id, n);
            let f = self.hold(&t, &place);
            return self.call_value(e, &f, a);
        }
        if n == "print" || n == "write" {
            // everything is computed first, then shown
            let mut shown = vec![];
            for (i, x) in a.list.iter().enumerate() {
                if i > 0 {
                    shown.push((String::new(), Ty::Bool));
                }
                let parts = if let Kind::Interp(p) = &x.kind { p.as_slice() } else { std::slice::from_ref(x) };
                for p in parts {
                    let t = self.ty_of(p);
                    shown.push((self.expr(p), t));
                }
            }
            self.line("out_lock();");
            for (v, t) in shown {
                if v.is_empty() {
                    self.line("out_char(' ');");
                } else {
                    self.show(&v, &t);
                }
            }
            if n == "print" {
                self.line("out_char('\\n');");
            }
            self.line("out_end();\nout_unlock();");
            return None;
        }
        if let Some(f) = crate::included::native(n) {
            let mut vals = vec![];
            for (x, want) in a.list.iter().zip(f.takes.chars()) {
                vals.push(match want {
                    'i' => self.coerced(x, &Ty::Int),
                    'd' => self.coerced(x, &Ty::Dec),
                    'a' => {
                        let t = self.ty_of(x);
                        let v = self.expr(x);
                        format!("{}, {}", to_val(&v, &t), self.desc(&t))
                    }
                    _ => self.expr(x),
                });
            }
            vals.push(line.to_string());
            let s = format!("{}({})", &n[1..], vals.join(", "));
            let t = (f.gives != ' ').then(|| self.ty_of(e));
            return self.call_c(self.web && web::WAIT.contains(&n), &s, t);
        }
        let types: Vec<Ty> = a.list.iter().map(|x| self.ty_of(x)).collect();
        let num = |g: &mut Self, i: usize, t: Ty| g.coerced(&a.list[i], &t);
        let ty = |g: &Self| g.ty_of(e);
        let s = match n {
            "ask" => {
                let v = if a.list.is_empty() {
                    "NULL".into()
                } else {
                    let v = self.expr(&a.list[0]);
                    self.to_text(&v, &types[0])
                };
                return self.call_c(self.web, &format!("ask({v}, {line})"), Some(Ty::Text));
            }
            "text" => {
                let v = self.expr(&a.list[0]);
                return Some(self.to_text(&v, &types[0]));
            }
            "number" => {
                let v = self.expr(&a.list[0]);
                if types[0] != Ty::Text {
                    return Some(v);
                }
                format!("t_number({v}, {line})")
            }
            "is_number" => format!("t_is_number({})", self.expr(&a.list[0])),
            "round" if types.len() == 2 => {
                let x = num(self, 0, Ty::Dec);
                let d = num(self, 1, Ty::Int);
                format!("f_round_to({x}, {d})")
            }
            "round" | "floor" | "ceil" => {
                let v = self.expr(&a.list[0]);
                if types[0] == Ty::Int {
                    return Some(v);
                }
                format!("f_to_int({n}({v}), {line})")
            }
            "abs" => {
                let v = self.expr(&a.list[0]);
                if types[0] == Ty::Dec {
                    format!("fabs({v})")
                } else {
                    format!("{v} < 0 ? i_sub(0, {v}, {line}) : {v}")
                }
            }
            "min" | "max" if types.len() > 1 => {
                let t = ty(self);
                let vals: Vec<String> = a.list.iter().map(|x| self.coerced(x, &t)).collect();
                let c = if n == "min" { "<" } else { ">" };
                let mut best = vals[0].clone();
                for v in &vals[1..] {
                    best = self.hold(&t, &format!("{v} {c} {best} ? {v} : {best}"));
                }
                return Some(best);
            }
            "min" | "max" | "sum" | "pick" => {
                let v = self.expr(&a.list[0]);
                let Ty::List(x) = &types[0] else { unreachable!() };
                let k = kind_letter(x);
                if n == "pick" {
                    format!("l{k}_pick({v}, {line})")
                } else {
                    format!("{n}_{k}({v}, {line})")
                }
            }
            "sqrt" | "log" => format!("f_{n}({}, {line})", num(self, 0, Ty::Dec)),
            "log10" => format!("f_log({}, {line}) * 0.43429448190325182765", num(self, 0, Ty::Dec)),
            "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "exp" => format!("{n}({})", num(self, 0, Ty::Dec)),
            "atan2" => {
                let x = num(self, 0, Ty::Dec);
                let y = num(self, 1, Ty::Dec);
                format!("atan2({x}, {y})")
            }
            "random" if types.is_empty() => "random_dec()".into(),
            "random" => {
                let x = num(self, 0, Ty::Int);
                let y = num(self, 1, Ty::Int);
                format!("random_int({x}, {y})")
            }
            "wait" => {
                let x = num(self, 0, Ty::Dec);
                return self.call_c(self.web, &format!("wait_seconds({x})"), None);
            }
            "time" => "now_seconds()".into(),
            "date" => "date_text()".into(),
            "args" => "args_list()".into(),
            "quit" | "clear" => {
                self.line(if n == "quit" { "quit();" } else { "clear_screen();" });
                return None;
            }
            "fail" => {
                let v = self.expr(&a.list[0]);
                let v = self.to_text(&v, &types[0]);
                self.line(&format!("fail_text({v}, {line});"));
                return None;
            }
            "color" => {
                let v = self.expr(&a.list[0]);
                let v = self.to_text(&v, &types[0]);
                let c = self.expr(&a.list[1]);
                format!("color_text({v}, {c}, {line})")
            }
            "list_files" => format!("list_files({}, {line})", self.expr(&a.list[0])),
            "folder_exists" => format!("path_kind({}) == 2", self.expr(&a.list[0])),
            "make_folder" => {
                let v = self.expr(&a.list[0]);
                self.line(&format!("make_folder({v}, {line});"));
                return None;
            }
            "len" => {
                let v = self.expr(&a.list[0]);
                return Some(self.length(&v, &types[0]));
            }
            "read_file" => format!("read_file({}, {line})", self.expr(&a.list[0])),
            "file_exists" => format!("path_kind({}) == 1", self.expr(&a.list[0])),
            "delete_file" => {
                let v = self.expr(&a.list[0]);
                self.line(&format!("delete_file({v}, {line});"));
                return None;
            }
            "write_file" | "append_file" => {
                let p = self.expr(&a.list[0]);
                let v = self.expr(&a.list[1]);
                let v = self.to_text(&v, &types[1]);
                let m = if n == "write_file" { "wb" } else { "ab" };
                self.line(&format!("write_file({p}, {v}, \"{m}\", {line});"));
                return None;
            }
            _ => unreachable!("builtin {n}"),
        };
        let t = ty(self);
        Some(self.hold(&t, &s))
    }

    fn method(&mut self, e: &Expr, v: &str, ot: &Ty, n: &str, a: &Args) -> Option<String> {
        let line = e.at.code();
        if n == "length" {
            return Some(self.length(v, ot));
        }
        if matches!(n, "add" | "insert" | "remove" | "remove_at" | "pop" | "sort" | "sort_by" | "clear" | "reverse" | "shuffle") {
            self.own(v, line);
        }
        let s = match ot {
            Ty::List(x) => {
                let k = kind_letter(x);
                let d = self.desc(x);
                match n {
                    "add" | "remove" => {
                        let i = self.coerced(&a.list[0], x);
                        let extra = if n == "remove" { format!(", {d}") } else { String::new() };
                        self.line(&format!("l{k}_{n}({v}, {i}{extra});"));
                        return None;
                    }
                    "insert" => {
                        let i = self.coerced(&a.list[0], &Ty::Int);
                        let y = self.coerced(&a.list[1], x);
                        self.line(&format!("l{k}_insert({v}, {i}, {y}, {line});"));
                        return None;
                    }
                    "sort" => {
                        self.line(&format!("sort_{k}({v}->data, {v}->len);"));
                        return None;
                    }
                    "sort_by" => {
                        if self.c.insts[self.inst].values.contains_key(&e.id) {
                            self.sort_with(e, v, x, &a.list[0]);
                        } else if let (Ty::Thing(t), Kind::Text(f)) = (&**x, &a.list[0].kind) {
                            let ft = self.c.ty(&self.c.things[*t].fields.iter().find(|y| y.0 == *f).unwrap().1);
                            let kind = match ft {
                                Ty::Dec => "K_DEC",
                                Ty::Bool => "K_BOOL",
                                Ty::Text => "K_TEXT",
                                _ => "K_INT",
                            };
                            self.line(&format!("sort_by({v}, offsetof(struct Thing{t}, f_{f}), {kind});"));
                        }
                        return None;
                    }
                    "clear" => {
                        self.line(&format!("{v}->len = 0;"));
                        return None;
                    }
                    "reverse" | "shuffle" => {
                        self.line(&format!("l{k}_{n}({v});"));
                        return None;
                    }
                    "remove_at" => {
                        let i = self.coerced(&a.list[0], &Ty::Int);
                        format!("l{k}_remove_at({v}, {i}, {line})")
                    }
                    "pop" => format!("l{k}_pop({v}, {line})"),
                    "find" => {
                        let i = self.coerced(&a.list[0], x);
                        format!("l{k}_find({v}, {i}, {d})")
                    }
                    "join" => {
                        let sep = if a.list.is_empty() { "(&t_empty)".into() } else { self.expr(&a.list[0]) };
                        format!("l_join({v}, {sep}, {d})")
                    }
                    "copy" => format!("l{k}_slice({v}, 0, {v}->len - 1)"),
                    _ => unreachable!(),
                }
            }
            Ty::Text => match n {
                "upper" => format!("t_case({v}, 1)"),
                "lower" => format!("t_case({v}, 0)"),
                "trim" | "lines" => format!("t_{n}({v})"),
                "split" => {
                    let sep = if a.list.is_empty() { "NULL".into() } else { self.expr(&a.list[0]) };
                    format!("t_split({v}, {sep}, {line})")
                }
                "replace" => {
                    let x = self.expr(&a.list[0]);
                    let y = self.expr(&a.list[1]);
                    format!("t_replace({v}, {x}, {y})")
                }
                "starts_with" => format!("t_starts({v}, {})", self.expr(&a.list[0])),
                "ends_with" => format!("t_ends({v}, {})", self.expr(&a.list[0])),
                "find" => format!("t_find({v}, {})", self.expr(&a.list[0])),
                _ => unreachable!(),
            },
            Ty::Map(k, x) => match n {
                "clear" => {
                    self.line(&format!("map_clear({v});"));
                    return None;
                }
                "remove" => {
                    let i = self.coerced(&a.list[0], k);
                    self.line(&format!("map_remove({v}, {}, {});", to_val(&i, k), is_text(k)));
                    return None;
                }
                "copy" => format!("map_copy({v})"),
                "keys" | "values" => {
                    let (t, f) = if n == "keys" { (k, "key") } else { (x, "val") };
                    let kl = kind_letter(t);
                    let r = self.hold(&Ty::List(t.clone()), &format!("l{kl}_new({v}->len)"));
                    let item = slot(&format!("{v}->items[i].{f}"), t);
                    self.line(&format!("for (int64_t i = 0; i < {v}->used; i++) if ({v}->items[i].live) l{kl}_add({r}, {item});"));
                    return Some(r);
                }
                "get" => {
                    let i = self.coerced(&a.list[0], k);
                    let d = self.coerced(&a.list[1], x);
                    let p = self.new_tmp();
                    self.line(&format!("Entry *{p} = map_look({v}, {}, {});", to_val(&i, k), is_text(k)));
                    format!("{p} ? {} : {d}", slot(&format!("{p}->val"), x))
                }
                _ => unreachable!(),
            },
            _ => unreachable!(),
        };
        let t = self.ty_of(e);
        Some(self.hold(&t, &s))
    }
}

/// `x + 2` is (x, 2), and 2 is (nothing, 2).
fn around(e: &Expr) -> Option<(Option<u32>, i64)> {
    match &e.kind {
        Kind::Name(_) => Some((Some(e.id), 0)),
        Kind::Int(n) => Some((None, *n)),
        Kind::Bin(op @ (Op::Add | Op::Sub), a, b) => match (&a.kind, &b.kind) {
            (Kind::Name(_), Kind::Int(n)) => Some((Some(a.id), if *op == Op::Add { *n } else { n.checked_neg()? })),
            (Kind::Int(n), Kind::Name(_)) if *op == Op::Add => Some((Some(b.id), *n)),
            _ => None,
        },
        _ => None,
    }
}

enum Target {
    Place(String, Ty),
    Item(String, String, Ty),
    Entry(String, String, Ty, Ty),
}

const RESIZE: [&str; 6] = ["add", "insert", "remove", "remove_at", "pop", "clear"];
const MOVE: [&str; 4] = ["sort", "sort_by", "reverse", "shuffle"];
/// See `safe_sums`: a loop with few turns, and a number that isn't huge.
const FEW: i128 = 1 << 40;
const HUGE: i64 = 1 << 62;
/// More than any whole number.
const FAR: i128 = 1 << 80;

/// What a loop changes, to know what stays the same.
struct Still<'a> {
    vars: &'a HashMap<u32, VarRef>,
    written: Vec<VarRef>,
    fields: Vec<String>,
    /// Lists of lists (or of things) keep the same items.
    lists: bool,
}
impl Still<'_> {
    fn keeps(&self, id: u32) -> bool {
        self.vars.get(&id).is_some_and(|v| *v != VarRef::Field && !self.written.contains(v))
    }
    fn same(&self, a: &Expr, b: &Expr) -> bool {
        match (&a.kind, &b.kind) {
            (Kind::Name(x), Kind::Name(y)) => x == y && self.vars.get(&a.id) == self.vars.get(&b.id),
            (Kind::Int(x), Kind::Int(y)) => x == y,
            (Kind::SelfRef, Kind::SelfRef) => true,
            (Kind::Field(o, x), Kind::Field(p, y)) => x == y && self.same(o, p),
            (Kind::Index(l, x), Kind::Index(m, y)) => {
                // `pi` has a name, but it is not a variable
                let place = |e: &Expr| around(e).map(|(x, add)| (x.map(|x| self.vars.get(&x)), add));
                self.same(l, m) && place(x).is_some() && place(x) == place(y)
            }
            _ => false,
        }
    }
}
fn lines<'a>(b: Body<'a>) -> &'a [Stmt] {
    if let Body::Lines(b) = b { b } else { &[] }
}

struct SafeList<'a> {
    list: &'a Expr,
    low: i64,
    high: i64,
    uses: Vec<(u32, i64)>,
}
