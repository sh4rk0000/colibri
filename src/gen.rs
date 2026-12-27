//! Typed program -> C. Every step gets its own temporary, so the order of
//! evaluation is always the order of the source; the C optimizer removes them.

use crate::check::*;
use crate::syntax::*;
use crate::web;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

struct Gen<'a> {
    c: &'a Checker,
    out: String,
    texts: HashMap<String, usize>,
    text_defs: String,
    descs: HashMap<String, usize>,
    desc_defs: String,
    inst: usize,
    tmp: usize,
    /// Places like `list[i]` already known to be inside the list, by expression.
    fast: HashMap<u32, String>,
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
fn is_text(t: &Ty) -> u8 {
    (*t == Ty::Text) as u8
}

/// `runtime` goes in front.
pub fn generate(c: &Checker, files: &[String], runtime: &str, web: bool) -> String {
    let mut g = Gen {
        c,
        out: String::new(),
        texts: HashMap::new(),
        text_defs: String::new(),
        descs: HashMap::new(),
        desc_defs: String::new(),
        inst: 0,
        tmp: 0,
        fast: HashMap::new(),
        around: vec![],
        jumps: false,
        workers: String::new(),
        loops: 0,
        shared_work: c.parallel.iter().flat_map(|(f, _)| c.reach(*f).into_iter().chain([*f])).collect(),
        in_parallel: false,
        owner: None,
        web,
        pausing: if web { web::pausing(c) } else { HashSet::new() },
        frame: vec![],
        framed: HashSet::new(),
        can_wait: false,
        places: vec![],
        place_count: 0,
    };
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
        g.function(i);
    }
    let included = c.program().included.clone();
    let name = |(f, inside): (&String, bool)| if inside { "NULL".into() } else { format!("{:?}", f.replace('\\', "/")) };
    let names: Vec<String> = files.iter().zip(included).map(name).collect();
    let _ = writeln!(head, "static const char *const all_files[] = {{{}}};", names.join(", "));
    let threads = if g.loops > 0 { "#define THREADS 1\n" } else { "" };
    if web {
        let tries = if g.loops > 0 || g.out.contains("Try y") { web::TRIES } else { "" };
        let code = web::finish(&(g.workers + &g.out));
        return format!("{tries}{threads}{runtime}{head}{}{}{code}{}", g.text_defs, g.desc_defs, web::START);
    }
    format!(
        "{threads}{runtime}{head}{}{}{}{}\nint main(int argc, char **argv) {{\n    rt_init(argc, argv, __builtin_frame_address(0));\n    file_names = all_files;\n    root_start = &G;\n    root_words = sizeof G / sizeof(void *);\n    program();\n    before_exit();\n    return 0;\n}}\n",
        g.text_defs, g.desc_defs, g.workers, g.out
    )
}

impl Gen<'_> {
    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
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
        inst.ret.is_some() || matches!(inst.code, Code::Init)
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
        if let Code::Init = inst.code {
            let t = inst.thing.unwrap();
            return format!("static inline struct Thing{t} *fn{i}(void)");
        }
        if let Some(t) = inst.thing {
            params.push(format!("struct Thing{t} *self"));
        }
        for (k, a) in inst.args.iter().enumerate() {
            params.push(format!("{}p{k}", ctype(&self.c.ty(a))));
        }
        let ret = inst.ret.as_ref().map_or("void ".to_string(), |t| ctype(&self.c.ty(t)));
        format!("static {ret}fn{i}({})", if params.is_empty() { "void".into() } else { params.join(", ") })
    }

    fn function(&mut self, i: usize) {
        if !self.web {
            return self.function_lines(i);
        }
        let before = std::mem::take(&mut self.out);
        self.frame.clear();
        self.framed.clear();
        self.places = vec![vec![]];
        self.can_wait = self.can_wait(i);
        self.function_lines(i);
        let all = std::mem::replace(&mut self.out, before);
        // a deep function needs more of the stack of the browser when it has many variables
        let mut all = all.replace("DEEP", &(64 + self.tmp * 8).to_string());
        if self.can_wait {
            let fields: String = self.frame.iter().map(|(c, n)| format!("{c}{n};\n")).collect();
            self.line(&format!("struct Frame{i} {{\nint at;\n{fields}}};"));
            let line = if let Code::Func(f) = &self.c.insts[i].code { f.at.code() } else { 0 };
            let start = format!("struct Frame{i} *F = pause_frame(sizeof *F, {line});\n{}", Self::go_back(&self.places[0]));
            all = all.replacen("@frame\n", &start, 1);
        }
        self.out.push_str(&all);
    }
    fn function_lines(&mut self, i: usize) {
        self.inst = i;
        self.tmp = 0;
        self.around.clear();
        self.jumps = false;
        self.in_parallel = self.shared_work.contains(&i);
        let c = self.c;
        let inst = &c.insts[i];
        let sig = if i == 0 { "static __attribute__((noinline)) void program(void)".into() } else { self.signature(i) };
        self.line(&format!("\n{sig} {{"));
        if self.web {
            self.line("@function");
            if inst.thing.is_some() && matches!(inst.code, Code::Func(_)) {
                self.line("@def self");
            }
            if self.can_wait {
                self.line("@frame");
            }
        }
        if let Code::Init = inst.code {
            let t = inst.thing.unwrap();
            let info = &c.things[t];
            let mut vals = vec![];
            for (k, (_, _, e)) in info.ast.fields.iter().enumerate() {
                let ty = c.ty(&info.fields[k].1);
                let v = self.coerced(e, &ty);
                vals.push(v);
            }
            let atomic = !info.fields.iter().any(|f| is_ptr(&c.ty(&f.1)));
            self.line(&format!("struct Thing{t} *self = gc_alloc(sizeof *self, {});", atomic as u8));
            for (v, (n, ..)) in vals.iter().zip(&info.ast.fields) {
                self.line(&format!("self->f_{n} = {v};"));
            }
            self.leave_frame();
            self.line("return self;\n}");
            return;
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
                if c.reach(i).contains(&i) {
                    let room = if self.web { ", DEEP" } else { "" };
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
    }

    // -------------------------------------------------------------- constants

    fn text(&mut self, s: &str) -> String {
        if let Some(n) = self.texts.get(s) {
            return format!("(&S{n})");
        }
        let n = self.texts.len();
        self.texts.insert(s.to_string(), n);
        let mut lit = String::new();
        for b in s.bytes() {
            match b {
                b' '..=b'~' if !matches!(b, b'"' | b'\\' | b'?') => lit.push(b as char),
                _ => {
                    let _ = write!(lit, "\\{b:03o}");
                }
            }
        }
        let _ = writeln!(self.text_defs, "static Text S{n} = {{{}, {}, \"{lit}\", NULL}};", s.len(), s.chars().count());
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
                let _ = writeln!(self.desc_defs, "static void *D{n}f(void) {{ {} }}", if self.web { web::FRESH } else { "return fnN();" }.replace('N', &info.init.unwrap().to_string()));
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
            VarRef::Local(i) => {
                let ty = c.ty(&c.insts[self.inst].locals[i].ty);
                let place = if self.inst == 0 && c.shared.contains(&i) { "G." } else if self.framed.contains(&i) { "F->" } else { "" };
                (format!("{place}v{i}"), ty)
            }
            VarRef::Global(i) => (format!("G.v{i}"), c.ty(&c.insts[0].locals[i].ty)),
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
                if let (Some(p), Ty::List(t)) = (self.fast.get(&e.id), &ot) {
                    let place = Target::Place(p.clone(), (**t).clone());
                    if let (true, Kind::Name(n)) = (self.in_parallel, &o.kind) {
                        self.owner = Some(self.var_ref(o.id, n).0);
                    }
                    return place;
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
    fn store(&mut self, t: &Target, v: &str, line: u32) {
        let s = match t {
            Target::Place(p, _) => format!("{p} = {v};"),
            Target::Item(l, i, t) => format!("*l{}_at({l}, {i}, {line}) = {v};", kind_letter(t)),
            Target::Entry(m, k, kt, t) => {
                format!("{} = {v};", slot_place(&format!("(*map_put({m}, {}, {}))", to_val(k, kt), is_text(kt)), t))
            }
        };
        self.line(&s);
        if let Target::Place(p, t) = t {
            if p.starts_with('v') {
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
        let line = s.at.code();
        match &s.kind {
            Do::Expr(e) => {
                self.any(e);
            }
            Do::Assign(l, r) if l.len() == 1 => {
                // the value first, then the place
                let vt = self.ty_of(&r[0]);
                let v = self.expr(&r[0]);
                let t = self.target(&l[0]);
                self.own_target(line);
                let v = self.convert(&v, &vt, &Self::target_type(&t), line);
                self.store(&t, &v, line);
            }
            Do::Assign(l, r) => {
                let vals: Vec<(String, Ty)> = r.iter().map(|e| (self.expr(e), self.ty_of(e))).collect();
                for (t, (v, vt)) in l.iter().zip(vals) {
                    let t = self.target(t);
                    self.own_target(line);
                    let v = self.convert(&v, &vt, &Self::target_type(&t), line);
                    self.store(&t, &v, line);
                }
            }
            Do::Change(t, op, e) => {
                let t = self.target(t);
                self.own_target(line);
                let vt = self.ty_of(e);
                let v = self.expr(e);
                let ty = Self::target_type(&t);
                let t = self.pin(t, line);
                let old = self.load(&t, line);
                let (new, nt) = self.math(*op, &old, &ty, &v, &vt, line);
                let new = self.convert(&new, &nt, &ty, line);
                self.store(&t, &new, line);
            }
            Do::If(c, a, b) => {
                let c = self.expr(c);
                self.line(&format!("if ({c}) {{"));
                self.block(a);
                if !b.is_empty() {
                    self.line("} else {");
                    self.block(b);
                }
                self.line("}");
            }
            Do::While(c, b) => {
                self.open_loop("for (;;) {");
                let c = self.expr(c);
                self.line(&format!("if (!{c}) break;"));
                self.turn(Body::Lines(b));
                self.close_loop();
            }
            Do::Repeat(None, b) => {
                self.open_loop("for (;;) {");
                self.turn(Body::Lines(b));
                self.close_loop();
            }
            Do::Repeat(Some(n), b) => {
                let n = self.coerced(n, &Ty::Int);
                let k = self.new_tmp();
                let (new, k) = self.var("int64_t ", &k);
                self.open_loop(&format!("for ({new}{k} = 0; {k} < {n}; {k}++) {{"));
                self.turn(Body::Lines(b));
                self.close_loop();
            }
            Do::For(names, e, b) => self.for_loop(names, e, Body::Lines(b)),
            Do::Return(None) => {
                self.leave_try(true);
                self.leave_frame();
                self.line("return;");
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
                let before = std::mem::take(&mut self.out);
                self.places.push(vec![]);
                self.block(a);
                let inside = self.places.pop().unwrap();
                let body = std::mem::replace(&mut self.out, before);
                self.out += &Self::go_back(&inside);
                self.out += &body;
                if let Some(p) = self.places.last_mut() {
                    p.extend(inside.into_iter().map(|(n, _)| (n, format!("b{y}"))));
                }
                self.around.pop();
                self.line(&format!("try_top = {y}.prev;\n}} else {{\ntry_top = {y}.prev;{back}"));
                if let Some((_, id)) = name {
                    self.loop_var(*id, "t_new(try_text, strlen(try_text))", &Ty::Text, line);
                }
                self.block(b);
                self.line("}");
            }
            Do::Return(Some(e)) => {
                let ret = self.c.ty(self.c.insts[self.inst].ret.as_ref().unwrap());
                let v = self.coerced(e, &ret);
                self.leave_try(true);
                self.leave_frame();
                self.line(&format!("return {v};"));
            }
            Do::Break | Do::Continue => {
                self.leave_try(false);
                self.line(if matches!(s.kind, Do::Break) { "break;" } else { "continue;" });
            }
            Do::Global(_) => {}
        }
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
        match b {
            Body::Lines(b) => self.block(b),
            Body::Each(list, t, v, test) => {
                if let Some(test) = test {
                    let c = self.expr(test);
                    self.line(&format!("if (!{c}) continue;"));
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
    }

    fn for_loop(&mut self, names: &[(String, u32)], e: &Expr, b: Body) {
        let line = e.at.code();
        let raw = self.new_tmp();
        if let Kind::Range(from, to, step) = &e.kind {
            let step_ty = step.as_ref().map(|s| self.ty_of(s));
            if step_ty == Some(Ty::Dec) {
                let a = self.coerced(from, &Ty::Dec);
                let z = self.coerced(to, &Ty::Dec);
                let s = self.coerced(step.as_ref().unwrap(), &Ty::Dec);
                self.line(&format!("if ({s} == 0) fail({line}, \"step can't be zero\");"));
                let (new, most) = self.var("double ", &format!("n{raw}"));
                self.line(&format!("{new}{most} = floor(({z} - {a}) / {s} + 1e-9);"));
                let (new, k) = self.var("int64_t ", &raw);
                self.open_loop(&format!("for ({new}{k} = 0; (double){k} <= {most}; {k}++) {{"));
                self.loop_var(names[0].1, &format!("({a} + (double){k} * {s})"), &Ty::Dec, line);
                self.turn(b);
                self.close_loop();
                return;
            }
            let a = self.coerced(from, &Ty::Int);
            let z = self.coerced(to, &Ty::Int);
            let step = step.as_ref().map(|s| self.coerced(s, &Ty::Int));
            // When every list[i] of the loop is surely inside its list, one check
            // before the loop replaces all the checks inside.
            let (new, k) = self.var("int64_t ", &raw);
            let lists = self.safe_lists(names[0].1, b);
            if !lists.is_empty() {
                let mut test = vec![];
                let mut places = vec![];
                for l in &lists {
                    let (v, t) = self.var_ref(l.id, &l.name);
                    let Ty::List(x) = &t else { unreachable!() };
                    let v = self.hold(&t, &v);
                    test.push(format!("{a} >= {} && {z} < {v}->len - {}", -l.low, l.high));
                    places.push((v, (**x).clone()));
                }
                if let Some(s) = &step {
                    test.push(format!("{s} > 0 && {s} < (1ll << 60)"));
                }
                self.line(&format!("if ({}) {{", test.join(" && ")));
                for ((v, x), l) in places.iter().zip(&lists) {
                    let c = if is_ptr(x) { "Ptr ".to_string() } else { ctype(x) };
                    let data = self.new_tmp();
                    let (new, data) = self.var(&format!("{c}*"), &data);
                    self.line(&format!("{new}{data} = {v}->data;"));
                    for (id, add) in &l.uses {
                        let cast = if is_ptr(x) { format!("({})", ctype(x)) } else { String::new() };
                        // a cast can't be written to, so pointers go through *(T *)&
                        let place = format!("{data}[{k} + {add}]");
                        let place = if cast.is_empty() { place } else { format!("(*({}*)&{place})", ctype(x)) };
                        self.fast.insert(*id, place);
                    }
                }
                self.open_loop(&format!("for ({new}{k} = {a}; {k} <= {z}; {k} += {}) {{", step.as_deref().unwrap_or("1")));
                self.loop_var(names[0].1, &k, &Ty::Int, line);
                self.turn(b);
                self.close_loop();
                for ((v, _), l) in places.iter().zip(&lists) {
                    self.line(&format!("KEEP({v});"));
                    for (id, _) in &l.uses {
                        self.fast.remove(id);
                    }
                }
                self.line("} else {");
            }
            match step {
                None => {
                    self.line(&format!("if ({z} == INT64_MAX) fail_big({line});"));
                    self.open_loop(&format!("for ({new}{k} = {a}; {k} <= {z}; {k}++) {{"));
                }
                Some(s) => {
                    self.line(&format!("if ({s} == 0) fail({line}, \"step can't be zero\");"));
                    let (new, over) = self.var("int64_t ", &format!("o{raw}"));
                    self.open_loop(&format!(
                        "for ({new}{k} = {a}, {over} = 0; !{over} && ({s} > 0 ? {k} <= {z} : {k} >= {z}); {over} = __builtin_add_overflow({k}, {s}, &{k})) {{"
                    ));
                }
            }
            self.loop_var(names[0].1, &k, &Ty::Int, line);
            self.turn(b);
            self.close_loop();
            if !lists.is_empty() {
                self.line("}");
            }
            return;
        }
        let t = self.ty_of(e);
        let v = self.expr(e);
        let last = names[names.len() - 1].1;
        let (new, k) = self.var("int64_t ", &raw);
        let (_, n) = self.var("int64_t ", &format!("n{raw}"));
        match &t {
            Ty::List(x) if !self.can_resize(b) => {
                let c = if is_ptr(x) { "Ptr ".to_string() } else { ctype(x) };
                let (to, data) = self.var(&format!("{c}*"), &format!("d{raw}"));
                self.line(&format!("{to}{data} = {v}->data;"));
                self.open_loop(&format!("for ({new}{k} = 0, {n} = {v}->len; {k} < {n}; {k}++) {{"));
                if names.len() == 2 {
                    self.loop_var(names[0].1, &k, &Ty::Int, line);
                }
                self.loop_var(last, &format!("({}){data}[{k}]", ctype(x)), x, line);
                self.turn(b);
                self.close_loop();
                self.line(&format!("KEEP({v});"));
                return;
            }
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
                self.loop_var(last, &format!("t_next({v}, &{n})"), &Ty::Text, line);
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
    }

    // -------------------------------------------------------------- list[i] without checks

    /// Could these lines change the size of a list? (calling a function: maybe)
    fn can_resize(&self, b: Body) -> bool {
        let mut yes = false;
        let mut look = |n: Node| match n {
            Node::Expr(e) => match &e.kind {
                Kind::Method(_, m, _) if matches!(m.as_str(), "add" | "insert" | "remove" | "remove_at" | "pop" | "clear") => yes = true,
                Kind::Call(..) | Kind::Method(..) if self.c.insts[self.inst].calls.contains_key(&e.id) => yes = true,
                _ => {}
            },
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

    /// The lists used as `list[i]`, `list[i + 1]`... in a loop over `i`, if nothing in it
    /// can change these lists, their size, or `i`.
    fn safe_lists(&self, loop_id: u32, body: Body) -> Vec<SafeList> {
        let Body::Lines(b) = body else { return vec![] };
        let vars = &self.c.insts[self.inst].vars;
        let i = vars[&loop_id];
        if self.can_resize(body) {
            return vec![];
        }
        let mut written = vec![]; // variables that change
        let mut fields = vec![];
        let mut found: Vec<SafeList> = vec![];
        let mut loops = false;
        walk(b, &mut |n| match n {
            Node::Stmt(s) => {
                let mut change = |t: &Expr| match &t.kind {
                    Kind::Name(n) => {
                        written.push((vars[&t.id], n.clone()));
                        fields.push(n.clone());
                    }
                    Kind::Field(_, n) => fields.push(n.clone()),
                    _ => {}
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
                let Kind::Index(l, x) = &e.kind else { return };
                let Kind::Name(name) = &l.kind else { return };
                let is_i = |e: &Expr| matches!(e.kind, Kind::Name(_)) && vars.get(&e.id) == Some(&i);
                let add = match &x.kind {
                    Kind::Name(_) if is_i(x) => 0,
                    Kind::Bin(Op::Add, a, b) => match (&a.kind, &b.kind) {
                        (_, Kind::Int(c)) if is_i(a) => *c,
                        (Kind::Int(c), _) if is_i(b) => *c,
                        _ => return,
                    },
                    Kind::Bin(Op::Sub, a, b) => match &b.kind {
                        Kind::Int(c) if is_i(a) => -*c,
                        _ => return,
                    },
                    _ => return,
                };
                if add.abs() > 1 << 30 || !matches!(self.ty_of(l), Ty::List(_)) {
                    return;
                }
                let var = vars[&l.id];
                match found.iter_mut().find(|f| f.var == var && f.name == *name) {
                    Some(f) => {
                        f.low = f.low.min(add);
                        f.high = f.high.max(add);
                        f.uses.push((e.id, add));
                    }
                    None => found.push(SafeList { var, name: name.clone(), id: l.id, low: add, high: add, uses: vec![(e.id, add)] }),
                }
            }
        });
        if loops || written.iter().any(|w| w.0 == i) {
            return vec![];
        }
        found.retain(|f| match f.var {
            VarRef::Field => !fields.contains(&f.name),
            v => !written.iter().any(|w| w.0 == v),
        });
        found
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
    fn math(&mut self, op: Op, a: &str, at: &Ty, b: &str, bt: &Ty, line: u32) -> (String, Ty) {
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
                let f = match op {
                    Op::Add => "i_add",
                    Op::Sub => "i_sub",
                    Op::Mul => "i_mul",
                    Op::IDiv => "i_div",
                    Op::Mod => "i_mod",
                    _ => "i_pow",
                };
                (format!("{f}({a}, {b}, {line})"), Ty::Int)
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
                let a = self.new_tmp();
                self.line(&format!("Text *{a}[] = {{{}}};", vals.join(", ")));
                self.hold(&Ty::Text, &format!("t_build({}, {a})", vals.len()))
            }
            Kind::Name(n) if !self.c.insts[self.inst].vars.contains_key(&e.id) => {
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
                let v = self.coerced(a, &t);
                self.line(&format!("{r} = {v};"));
                self.def(&r, &t);
                self.line("} else {");
                let v = self.coerced(b, &t);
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
                let s = if t == Ty::Dec { format!("-({v})") } else { format!("i_sub(0, {v}, {line})") };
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
                let w = self.expr(b);
                self.line(&format!("{r} = {w};\n}}"));
                r
            }
            Kind::In(a, b) => {
                let at = self.ty_of(a);
                let x = self.expr(a);
                if let Kind::Range(p, q, _) = &b.kind {
                    let p = self.expr(p);
                    let q = self.expr(q);
                    return Some(self.hold(&Ty::Bool, &format!("{x} >= {p} && {x} <= {q}")));
                }
                let bt = self.ty_of(b);
                let l = self.expr(b);
                let s = match &bt {
                    Ty::Text => format!("t_has({l}, {x})"),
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
                let x = self.expr(a);
                let y = self.expr(b);
                let c = match op {
                    Op::Eq => "==",
                    Op::Ne => "!=",
                    Op::Lt => "<",
                    Op::Le => "<=",
                    Op::Gt => ">",
                    Op::Ge => ">=",
                    _ => return Some(self.math(*op, &x, &at, &y, &bt, line).0),
                };
                let not = if *op == Op::Ne { "!" } else { "" };
                let s = match &at {
                    Ty::Text if c == "==" || c == "!=" => format!("{not}t_eq({x}, {y})"),
                    Ty::Text => format!("t_cmp({x}, {y}) {c} 0"),
                    Ty::List(_) | Ty::Map(..) => {
                        let p = self.new_tmp();
                        self.line(&format!("void *{p}[2] = {{{x}, {y}}};"));
                        let d = self.desc(&at);
                        format!("{not}slot_eq(&{p}[0], &{p}[1], {d}, 0)")
                    }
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
                if let Ty::Thing(_) = ot {
                    let t = self.ty_of(e);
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
                return self.method(e, &v, &ot, n, a);
            }
        })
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
                if let (Kind::Name(name), Some(v @ VarRef::Local(_))) = (&e.kind, inst.vars.get(&e.id)) {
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
        let (jumps, was) = (std::mem::replace(&mut self.jumps, false), std::mem::replace(&mut self.in_parallel, true));
        let framed = std::mem::take(&mut self.framed);
        let can_wait = std::mem::take(&mut self.can_wait);
        self.line(&format!("static void turns{n}(Job *job, int64_t from, int64_t to, void *mine, int64_t *at) {{"));
        if self.web {
            self.line("@function\n@def mine");
        }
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
        let body = std::mem::replace(&mut self.out, outside);
        self.framed = framed;
        self.can_wait = can_wait;
        self.around = around;
        self.fast = fast;
        self.jumps = jumps;
        self.in_parallel = was;
        let room: String = seen.iter().map(|(t, n, _)| format!("    {t}{n};\n")).collect();
        let _ = writeln!(self.workers, "struct Seen{n} {{\n{room}}};\n{body}");

        let k = kind_letter(x);
        let vals: Vec<String> = seen.iter().map(|s| s.2.clone()).collect();
        let r = self.hold(&t, &format!("l{k}_new({count})"));
        let j = self.new_tmp();
        self.line(&format!("{r}->len = {count};\nstruct Seen{n} s{j} = {{{}}};", vals.join(", ")));
        self.line(&format!("Job j{j} = {{.run = turns{n}, .seen = &s{j}, .out = (char *){r}->data, .count = {count}}};"));
        if test.is_some() {
            self.line(&format!("if (!(j{j}.keep = calloc((size_t){count} + 1, 1))) out_of_memory();"));
        }
        self.line(&format!("parallel(&j{j}, in_parallel ? lP_new(0) : NULL);"));
        if test.is_some() {
            self.line(&format!("if (j{j}.bad == INT64_MAX) {{\nint64_t n = 0;\nfor (int64_t i = 0; i < {count}; i++) if (j{j}.keep[i]) {r}->data[n++] = {r}->data[i];\n{r}->len = n;\n}}\nfree(j{j}.keep);"));
        }
        self.line(&format!("if (j{j}.bad != INT64_MAX) fail(j{j}.bad_line, \"%s\", j{j}.bad_text);\nKEEP({source});"));
        r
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
        let s = format!("fn{i}({})", args.join(", "));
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
                let r = self.call_c(self.can_wait(i), &format!("fn{i}()"), Some(Ty::Thing(t))).unwrap();
                for (k, v) in sets {
                    self.line(&format!("{r}->f_{} = {v};", names[k].0));
                }
                return Some(r);
            }
            let this = inst.thing.map(|_| "self".to_string());
            return self.call_inst(i, this, n, a, e);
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
                        if let (Ty::Thing(t), Kind::Text(f)) = (&**x, &a.list[0].kind) {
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

enum Target {
    Place(String, Ty),
    Item(String, String, Ty),
    Entry(String, String, Ty, Ty),
}

struct SafeList {
    var: VarRef,
    name: String,
    id: u32,
    low: i64,
    high: i64,
    uses: Vec<(u32, i64)>,
}

pub enum Node<'a> {
    Stmt(&'a Stmt),
    Expr(&'a Expr),
}
/// Visits every line and every value.
pub fn walk(b: &[Stmt], f: &mut dyn FnMut(Node)) {
    for s in b {
        f(Node::Stmt(s));
        match &s.kind {
            Do::Expr(e) | Do::Return(Some(e)) => walk_expr(e, f),
            Do::Assign(l, r) => l.iter().chain(r).for_each(|e| walk_expr(e, f)),
            Do::Change(a, _, b) => {
                walk_expr(a, f);
                walk_expr(b, f);
            }
            Do::If(c, x, y) => {
                walk_expr(c, f);
                walk(x, f);
                walk(y, f);
            }
            Do::While(e, x) | Do::Repeat(Some(e), x) | Do::For(_, e, x) => {
                walk_expr(e, f);
                walk(x, f);
            }
            Do::Repeat(None, x) => walk(x, f),
            Do::Try(x, _, y) => {
                walk(x, f);
                walk(y, f);
            }
            Do::Return(None) | Do::Break | Do::Continue | Do::Global(_) => {}
        }
    }
}
pub fn walk_expr(e: &Expr, f: &mut dyn FnMut(Node)) {
    f(Node::Expr(e));
    match &e.kind {
        Kind::Interp(v) | Kind::List(v) => v.iter().for_each(|e| walk_expr(e, f)),
        Kind::Map(v) => v.iter().for_each(|(a, b)| {
            walk_expr(a, f);
            walk_expr(b, f);
        }),
        Kind::Neg(a) | Kind::Not(a) | Kind::Field(a, _) | Kind::Parallel(a) => walk_expr(a, f),
        Kind::And(a, b) | Kind::Or(a, b) | Kind::In(a, b) | Kind::Bin(_, a, b) | Kind::Index(a, b) => {
            walk_expr(a, f);
            walk_expr(b, f);
        }
        Kind::Range(a, b, c) => {
            walk_expr(a, f);
            walk_expr(b, f);
            if let Some(c) = c {
                walk_expr(c, f);
            }
        }
        Kind::Pick(a, b, c) => {
            walk_expr(a, f);
            walk_expr(b, f);
            walk_expr(c, f);
        }
        Kind::Each(a, _, b, c) => {
            walk_expr(a, f);
            walk_expr(b, f);
            if let Some(c) = c {
                walk_expr(c, f);
            }
        }
        Kind::Call(_, a) => a.list.iter().chain(a.named.iter().map(|x| &x.1)).for_each(|e| walk_expr(e, f)),
        Kind::Method(o, _, a) => {
            walk_expr(o, f);
            a.list.iter().chain(a.named.iter().map(|x| &x.1)).for_each(|e| walk_expr(e, f));
        }
        Kind::Int(_) | Kind::Dec(_) | Kind::Bool(_) | Kind::Text(_) | Kind::Name(_) | Kind::SelfRef => {}
    }
}
