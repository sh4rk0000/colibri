//! `import`: each imported file keeps its names for itself. Inside `shapes.coli` a function is
//! called `area`, everybody else says `shapes.area`. This pass runs right after reading the
//! files, and writes the long name everywhere, so that the rest of the compiler sees one program.

use crate::check::{closest, collect, BUILTINS};
use crate::syntax::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What one module has at its left edge.
#[derive(Default)]
struct Own {
    calls: HashSet<String>, // functions and things
    things: HashSet<String>,
    vars: HashSet<String>,
}

struct Renamer<'a> {
    modules: &'a [Module],
    own: &'a [Own],
    here: usize,
    fields: HashSet<String>,
    methods: HashSet<String>,
    /// names of the function we are in, then those of the loops around
    locals: Vec<String>,
    globals: HashSet<String>,
}

pub fn separate(files: &Files, prog: &mut Program) -> Res<()> {
    if files.modules.len() == 1 {
        return Ok(());
    }
    let of = |at: Pos| files.module_of[at.file as usize];
    let mut own: Vec<Own> = files.modules.iter().map(|_| Own::default()).collect();
    for f in &prog.funcs {
        own[of(f.at)].calls.insert(f.name.clone());
    }
    for t in &prog.things {
        own[of(t.at)].calls.insert(t.name.clone());
        own[of(t.at)].things.insert(t.name.clone());
    }
    for s in &prog.main {
        collect(std::slice::from_ref(s), &mut own[of(s.at)].vars, &mut HashSet::new(), &mut false);
    }
    for (m, o) in files.modules.iter().zip(&own) {
        for (name, (_, at)) in &m.imports {
            if o.calls.contains(name) || o.vars.contains(name) {
                return err_hint(*at, format!("`{name}` is also the name of something else here"), format!("give it another name: import {name} as other"));
            }
        }
    }
    let renamer = |here: usize| Renamer {
        modules: &files.modules,
        own: &own,
        here,
        fields: HashSet::new(),
        methods: HashSet::new(),
        locals: vec![],
        globals: HashSet::new(),
    };
    for f in &mut prog.funcs {
        let f = Rc::get_mut(f).expect("nobody else has it yet");
        let mut r = renamer(of(f.at));
        r.func(f)?;
        f.name = r.long(&f.name);
    }
    for t in &mut prog.things {
        let t = Rc::get_mut(t).expect("nobody else has it yet");
        let mut r = renamer(of(t.at));
        for (_, _, e) in &mut t.fields {
            r.expr(e)?;
        }
        r.fields = t.fields.iter().map(|f| f.0.clone()).collect();
        r.methods = t.methods.iter().map(|m| m.name.clone()).collect();
        for m in &mut t.methods {
            r.func(Rc::get_mut(m).expect("nobody else has it yet"))?;
        }
        t.name = r.long(&t.name);
    }
    for s in &mut prog.main {
        renamer(of(s.at)).stmt(s)?;
    }
    Ok(())
}

impl Renamer<'_> {
    fn long(&self, name: &str) -> String {
        self.long_in(self.here, name)
    }
    fn long_in(&self, module: usize, name: &str) -> String {
        match self.modules[module].name.as_str() {
            "" => name.to_string(),
            m => format!("{m}.{name}"),
        }
    }
    /// Whether the name is a variable of the function or loop we are in.
    fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|l| l == name) || self.fields.contains(name)
    }
    /// The module that this expression names, if it does.
    fn module(&self, e: &Expr) -> Option<(usize, String)> {
        match &e.kind {
            Kind::Name(n) if !self.is_local(n) && !self.globals.contains(n) => {
                self.modules[self.here].imports.get(n).map(|m| (m.0, n.clone()))
            }
            _ => None,
        }
    }

    fn func(&mut self, f: &mut Func) -> Res<()> {
        let (mut names, mut globals) = (HashSet::new(), HashSet::new());
        collect(&f.body, &mut names, &mut globals, &mut false);
        self.locals = f.params.iter().map(|p| p.name.clone()).chain(names.difference(&globals).cloned()).collect();
        self.globals = globals;
        self.block(&mut f.body)
    }
    fn block(&mut self, b: &mut [Stmt]) -> Res<()> {
        b.iter_mut().try_for_each(|s| self.stmt(s))
    }
    fn inside(&mut self, names: &[(String, u32)], b: &mut [Stmt]) -> Res<()> {
        let n = self.locals.len();
        self.locals.extend(names.iter().map(|x| x.0.clone()));
        self.block(b)?;
        self.locals.truncate(n);
        Ok(())
    }
    fn target(&mut self, e: &mut Expr) -> Res<()> {
        if let Kind::Field(o, x) = &e.kind {
            if let Some((_, m)) = self.module(o) {
                return err_hint(e.at, format!("`{m}.{x}` can only be changed inside `{m}`"), format!("make a function in {m} that changes it"));
            }
        }
        self.expr(e)
    }
    fn stmt(&mut self, s: &mut Stmt) -> Res<()> {
        match &mut s.kind {
            Do::Expr(e) => self.expr(e),
            Do::Assign(l, r) => {
                r.iter_mut().try_for_each(|e| self.expr(e))?;
                l.iter_mut().try_for_each(|e| self.target(e))
            }
            Do::Change(l, _, r) => {
                self.target(l)?;
                self.expr(r)
            }
            Do::If(c, a, b) => {
                self.expr(c)?;
                self.block(a)?;
                self.block(b)
            }
            Do::While(c, b) => {
                self.expr(c)?;
                self.block(b)
            }
            Do::Repeat(n, b) => {
                n.iter_mut().try_for_each(|e| self.expr(e))?;
                self.block(b)
            }
            Do::For(names, e, b) => {
                self.expr(e)?;
                self.inside(names, b)
            }
            Do::Try(a, name, b) => {
                self.block(a)?;
                self.inside(name.as_slice(), b)
            }
            Do::Match(e, cases, other) => {
                self.expr(e)?;
                for c in cases {
                    c.values.iter_mut().try_for_each(|e| self.expr(e))?;
                    self.block(&mut c.body)?;
                }
                other.iter_mut().try_for_each(|b| self.block(b))
            }
            Do::Return(e) => e.iter_mut().try_for_each(|e| self.expr(e)),
            Do::Global(names) => {
                for n in names {
                    *n = self.long(n);
                }
                Ok(())
            }
            Do::Break | Do::Continue | Do::Pass => Ok(()),
        }
    }
    fn args(&mut self, a: &mut Args) -> Res<()> {
        a.list.iter_mut().chain(a.named.iter_mut().map(|x| &mut x.1)).try_for_each(|e| self.expr(e))
    }
    /// Something of an included module that a program can't use.
    fn hidden(&self, m: usize, x: &str) -> bool {
        self.modules[m].included && crate::included::hidden(&self.long_in(m, x))
    }
    fn nothing<T>(&self, m: usize, name: &str, x: &str, at: Pos) -> Res<T> {
        let own = &self.own[m];
        let mut all: Vec<&str> = own.calls.iter().chain(&own.vars).map(|s| s.as_str()).filter(|n| !self.hidden(m, n)).collect();
        all.sort();
        let near = closest(x, all.iter().copied()).map(|c| format!("did you mean `{name}.{c}`?"));
        if self.modules[m].hides {
            let hint = near.unwrap_or(format!("for your own file {name}.coli, write: import \"./{name}\""));
            return err_hint(at, format!("`{name}` comes with Colibri, and it has no `{x}`"), hint);
        }
        let hint = near.unwrap_or_else(|| if all.is_empty() { "it is empty".to_string() } else { format!("it has: {}", all.join(", ")) });
        err_hint(at, format!("`{name}` has no `{x}`"), hint)
    }
    fn expr(&mut self, e: &mut Expr) -> Res<()> {
        let at = e.at;
        match &mut e.kind {
            Kind::Int(_) | Kind::Dec(_) | Kind::Bool(_) | Kind::Text(_) | Kind::SelfRef => Ok(()),
            Kind::Name(n) => {
                let own = &self.own[self.here];
                if self.globals.contains(n) || !self.is_local(n) && (own.vars.contains(n) || own.calls.contains(n) && !self.methods.contains(n)) {
                    *n = self.long(n);
                } else if !self.is_local(n) && self.modules[self.here].imports.contains_key(n) {
                    return err_hint(at, format!("`{n}` is a file of functions, not a value"), format!("use something inside it, like {n}.name(...)"));
                }
                Ok(())
            }
            Kind::Interp(v) | Kind::List(v) => v.iter_mut().try_for_each(|e| self.expr(e)),
            Kind::Map(v) => v.iter_mut().try_for_each(|(k, v)| self.expr(k).and_then(|_| self.expr(v))),
            Kind::Neg(a) | Kind::Not(a) | Kind::Parallel(a) => self.expr(a),
            Kind::And(a, b) | Kind::Or(a, b) | Kind::In(a, b) | Kind::Bin(_, a, b) | Kind::Index(a, b) => {
                self.expr(a)?;
                self.expr(b)
            }
            Kind::Range(a, b, c) => {
                self.expr(a)?;
                self.expr(b)?;
                c.iter_mut().try_for_each(|e| self.expr(e))
            }
            Kind::Pick(a, b, c) => {
                self.expr(a)?;
                self.expr(b)?;
                self.expr(c)
            }
            Kind::Each(value, names, list, test) => {
                self.expr(list)?;
                let n = self.locals.len();
                self.locals.extend(names.iter().map(|x| x.0.clone()));
                self.expr(value)?;
                test.iter_mut().try_for_each(|e| self.expr(e))?;
                self.locals.truncate(n);
                Ok(())
            }
            Kind::Call(n, a) => {
                let own = &self.own[self.here];
                // a variable can hold a function
                let var = self.globals.contains(n) || !self.is_local(n) && own.vars.contains(n) && !BUILTINS.contains(&n.as_str());
                if !self.methods.contains(n) && (own.calls.contains(n) || var) {
                    *n = self.long(n);
                }
                self.args(a)
            }
            Kind::CallIt(f, a) => {
                self.expr(f)?;
                self.args(a)
            }
            Kind::Method(o, x, a) => {
                self.args(a)?;
                let Some((m, name)) = self.module(o) else { return self.expr(o) };
                if self.hidden(m, x) {
                    return self.nothing(m, &name, x, at);
                }
                if self.own[m].calls.contains(x) || self.own[m].vars.contains(x) {
                    e.kind = Kind::Call(self.long_in(m, x), std::mem::take(a));
                    return Ok(());
                }
                self.nothing(m, &name, x, at)
            }
            Kind::Field(o, x) => {
                let Some((m, name)) = self.module(o) else { return self.expr(o) };
                if self.hidden(m, x) {
                    return self.nothing(m, &name, x, at);
                }
                if self.own[m].things.contains(x) {
                    return err_hint(at, format!("`{name}.{x}` needs ( ) to be used"), format!("{name}.{x}(...)"));
                }
                if self.own[m].vars.contains(x) || self.own[m].calls.contains(x) {
                    e.kind = Kind::Name(self.long_in(m, x));
                    return Ok(());
                }
                self.nothing(m, &name, x, at)
            }
        }
    }
}

/// Names that people import by habit, but that are always there.
pub const INCLUDED: &[&str] = &["math", "random", "time", "os", "sys", "io", "re", "datetime", "string", "pathlib", "colorama"];

pub type Imports = HashMap<String, (usize, Pos)>;
/// One file with a name of its own (or several, joined by `use`). The first one is the program, without a name.
#[derive(Default)]
pub struct Module {
    pub name: String,
    pub imports: Imports,
    /// It comes with Colibri.
    pub included: bool,
    /// It comes with Colibri, and there is a file with the same name next to the program.
    pub hides: bool,
}
