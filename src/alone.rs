//! Small things made of numbers, like a point or a color, that need no place of their own in the
//! memory. Making one is then as quick as computing its numbers. The program can't tell the
//! difference: only one expression, one variable or one field of another thing ever knows it.
//! (With texts or lists inside, making these costs more than the thing itself: nothing to win.)
//!
//! Everything starts as if it were possible. Each round looks at all the functions and crosses out
//! what was wrong, until nothing changes.

use crate::check::*;
use crate::syntax::*;
use std::collections::{HashMap, HashSet};

/// More fields than that are better moved with a pointer.
const SMALL: usize = 16;
/// The place of `self` among the variables of a function.
const SELF: usize = usize::MAX;

/// What is done with a value.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    /// One of its fields is read at once.
    Read,
    /// It is needed until the end of the expression, not after.
    Lent,
    /// Somebody can still have it later.
    Kept,
}
/// A thing, and the place of one of its fields.
type Field = (usize, usize);

pub struct Alone<'a> {
    c: &'a Checker,
    /// The kinds of things that can be like that.
    pub small: Vec<bool>,
    /// The functions where a thing can be on the stack.
    able: Vec<bool>,
    /// The functions called from a `parallel`: they look who made what they change.
    shared_work: HashSet<usize>,
    /// The functions that give a new thing: they write it where the caller says.
    gives: HashSet<usize>,
    /// The variables (of a function) whose thing somebody else can know.
    known: HashSet<(usize, usize)>,
    /// The fields whose thing somebody else can know.
    shared: HashSet<Field>,
    /// The fields that each function changes, without those that it calls.
    changes: Vec<HashSet<Field>>,
    /// The things that are only needed in their expression.
    short: HashSet<(usize, u32)>,
    /// The functions that give such a thing. A `return f(x)` is not enough: it gives in turn what
    /// `f` gives, so this function and `f` are in `passed`, and `returned` has the call.
    wanted: HashSet<usize>,
    passed: Vec<(usize, usize)>,
    returned: HashSet<(usize, u32)>,
    /// In the current expression: the fields that are lent, and the functions called.
    lent: Vec<Field>,
    called: Vec<usize>,
}

impl<'a> Alone<'a> {
    /// `no_stack`: the functions that can stop in the middle, in a web page.
    pub fn new(c: &'a Checker, no_stack: &HashSet<usize>, shared_work: &HashSet<usize>) -> Alone<'a> {
        let prog = c.program();
        let ok = |t: &ThingInfo| t.fields.len() <= SMALL && t.fields.iter().all(|f| matches!(c.ty(&f.1), Ty::Int | Ty::Dec | Ty::Bool));
        let small: Vec<bool> = c.things.iter().map(ok).collect();
        let size = |l: &Local| if let Ty::Thing(t) = c.ty(&l.ty) { if small[t] { c.things[t].fields.len() } else { 0 } } else { 0 };
        let able = |i: usize| {
            // the stack isn't endless, and the C compiler takes minutes when there is too much on it
            let mut yes = !no_stack.contains(&i) && c.insts[i].locals.iter().filter(|l| !l.is_loop).map(size).sum::<usize>() < 1000;
            let mut look = |n: Node| yes &= !matches!(n, Node::Stmt(Stmt { kind: Do::Try(..), .. }));
            match &c.insts[i].code {
                Code::Main => walk(&prog.main, &mut look),
                Code::Func(f) => walk(&f.body, &mut look),
                Code::Init => {}
            }
            yes
        };
        let mut a = Alone {
            c,
            able: (0..c.insts.len()).map(able).collect(),
            small,
            shared_work: shared_work.clone(),
            gives: HashSet::new(),
            known: HashSet::new(),
            shared: HashSet::new(),
            changes: vec![HashSet::new(); c.insts.len()],
            short: HashSet::new(),
            wanted: HashSet::new(),
            passed: vec![],
            returned: HashSet::new(),
            lent: vec![],
            called: vec![],
        };
        if !a.small.contains(&true) {
            return a;
        }
        a.gives = (0..c.insts.len()).filter(|i| a.able[*i] && matches!(c.insts[*i].code, Code::Func(_)) && c.insts[*i].ret.as_ref().is_some_and(|t| a.is_small(t))).collect();
        loop {
            let before = a.size();
            a.short.clear();
            a.wanted.clear();
            a.passed.clear();
            for i in 0..c.insts.len() {
                a.function(i, &prog);
            }
            if a.size() != before {
                continue;
            }
            // nothing is won when all the callers keep what the function gives
            while let Some(p) = a.passed.iter().position(|p| a.wanted.contains(&p.0)) {
                let (_, to) = a.passed.swap_remove(p);
                a.wanted.insert(to);
            }
            let wanted = std::mem::take(&mut a.wanted);
            a.gives.retain(|i| wanted.contains(i));
            if a.size() == before {
                return a;
            }
        }
    }
    fn size(&self) -> [usize; 4] {
        [self.gives.len(), self.known.len(), self.shared.len(), self.changes.iter().map(|c| c.len()).sum()]
    }

    // -------------------------------------------------------------- the answers

    /// Is the thing made by this expression on the stack?
    pub fn is_short(&self, inst: usize, id: u32) -> bool {
        self.short.contains(&(inst, id))
    }
    /// Does this variable hold its thing itself?
    pub fn is_var(&self, inst: usize, v: VarRef) -> bool {
        let VarRef::Local(k) = v else { return false };
        let i = &self.c.insts[inst];
        let mine = !i.params.contains(&k) && !i.locals[k].is_loop && !(inst == 0 && self.c.shared.contains(&k));
        mine && self.able[inst] && !self.known.contains(&(inst, k)) && self.is_small(&i.locals[k].ty)
    }
    /// Is the thing of this field only known there?
    fn is_field(&self, thing: usize, field: usize) -> bool {
        !self.shared.contains(&(thing, field)) && self.is_small(&self.c.things[thing].fields[field].1)
    }
    /// Can a function write a new thing over the one in this field?
    pub fn can_copy(&self, inst: usize, thing: usize, field: usize) -> bool {
        self.able[inst] && self.is_field(thing, field)
    }
    pub fn gives(&self, inst: usize) -> bool {
        self.gives.contains(&inst)
    }
    /// The same, for what is on the left of a `=` in a function.
    pub fn in_place(&self, inst: usize, target: &Expr) -> bool {
        match self.field_of(inst, target) {
            Some((thing, field)) => self.can_copy(inst, thing, field),
            None => matches!(target.kind, Kind::Name(_)) && self.is_var(inst, self.c.insts[inst].vars[&target.id]),
        }
    }

    // -------------------------------------------------------------- the search

    fn is_small(&self, t: &Ty) -> bool {
        matches!(self.c.ty(t), Ty::Thing(t) if self.small[t])
    }
    fn thing_of(&self, inst: usize, e: &Expr) -> Option<usize> {
        match self.c.insts[inst].types.get(&e.id).map(|t| self.c.ty(t)) {
            Some(Ty::Thing(t)) => Some(t),
            _ => None,
        }
    }
    /// The field that `x` or `p.x` is, if it is one.
    fn field_of(&self, inst: usize, e: &Expr) -> Option<Field> {
        let (thing, name) = match &e.kind {
            Kind::Name(n) if self.c.insts[inst].vars.get(&e.id) == Some(&VarRef::Field) => (self.c.insts[inst].thing?, n),
            Kind::Field(o, n) => (self.thing_of(inst, o)?, n),
            _ => return None,
        };
        Some((thing, self.c.things[thing].fields.iter().position(|f| f.0 == *name)?))
    }
    /// Does this expression make a new thing, that nobody knows yet?
    fn is_new(&self, inst: usize, e: &Expr) -> bool {
        match &e.kind {
            Kind::Pick(_, a, b) => self.is_new(inst, a) && self.is_new(inst, b),
            Kind::Call(..) | Kind::Method(..) | Kind::CallIt(..) => {
                let mut all = self.c.insts[inst].called(e.id).peekable();
                all.peek().is_some() && all.all(|i| matches!(self.c.insts[i].code, Code::Init) || self.gives(i))
            }
            _ => false,
        }
    }

    fn function(&mut self, i: usize, prog: &Program) {
        let c = self.c;
        match &c.insts[i].code {
            Code::Main => self.lines(i, &prog.main),
            Code::Func(f) => self.lines(i, &f.body),
            Code::Init => {
                let t = c.insts[i].thing.unwrap();
                for (k, f) in c.things[t].ast.fields.iter().enumerate() {
                    self.put(i, (t, k), &f.2);
                    self.whole(i, &[(&f.2, Use::Kept)]);
                }
            }
        }
    }
    fn lines(&mut self, i: usize, b: &[Stmt]) {
        for s in b {
            match &s.kind {
                Do::Expr(e) => self.whole(i, &[(e, Use::Lent)]),
                Do::Assign(l, r) => {
                    for (t, e) in l.iter().zip(r) {
                        self.assign(i, t, e);
                    }
                }
                Do::Change(t, _, e) => {
                    self.target(i, t);
                    // the place is found before the value
                    let t = match &t.kind {
                        Kind::Field(o, _) => o,
                        _ => t,
                    };
                    self.whole(i, &[(t, Use::Lent), (e, Use::Lent)]);
                }
                Do::If(e, a, b) => {
                    self.whole(i, &[(e, Use::Lent)]);
                    self.lines(i, a);
                    self.lines(i, b);
                }
                Do::While(e, b) | Do::Repeat(Some(e), b) | Do::For(_, e, b) => {
                    self.whole(i, &[(e, Use::Lent)]);
                    self.lines(i, b);
                }
                Do::Repeat(None, b) => self.lines(i, b),
                Do::Try(a, _, b) => {
                    self.lines(i, a);
                    self.lines(i, b);
                }
                Do::Match(e, cases, other) => {
                    let all: Vec<_> = std::iter::once(e).chain(cases.iter().flat_map(|c| &c.values)).map(|e| (e, Use::Kept)).collect();
                    self.whole(i, &all);
                    cases.iter().map(|c| &c.body).chain(other).for_each(|b| self.lines(i, b));
                }
                Do::Return(Some(e)) => {
                    let own = matches!(e.kind, Kind::Name(_)) && self.c.insts[i].vars.get(&e.id).is_some_and(|v| self.is_var(i, *v));
                    if !own && !self.is_new(i, e) {
                        self.gives.remove(&i);
                    }
                    let gives = self.gives(i);
                    self.pass(i, e);
                    self.whole(i, &[(e, if gives { Use::Lent } else { Use::Kept })]);
                }
                Do::Return(None) | Do::Break | Do::Continue | Do::Pass | Do::Global(_) => {}
            }
        }
    }
    fn pass(&mut self, i: usize, e: &Expr) {
        if let Kind::Pick(_, a, b) = &e.kind {
            self.pass(i, a);
            self.pass(i, b);
        }
        self.returned.insert((i, e.id));
    }
    fn assign(&mut self, i: usize, t: &Expr, e: &Expr) {
        self.target(i, t);
        if let Some(f) = self.field_of(i, t) {
            self.put(i, f, e);
            self.changes[i].insert(f);
        } else if let (Kind::Name(_), false) = (&t.kind, self.is_new(i, e)) {
            if let VarRef::Local(k) = self.c.insts[i].vars[&t.id] {
                self.known.insert((i, k));
            }
        }
        let how = if self.in_place(i, t) { Use::Lent } else { Use::Kept };
        self.whole(i, &[(e, how)]);
        match &t.kind {
            Kind::Field(o, _) => self.whole(i, &[(o, Use::Lent)]),
            Kind::Index(..) => self.whole(i, &[(t, Use::Kept)]),
            _ => {}
        }
    }
    /// A `parallel` looks who made the thing that is changed: it must be a real one.
    fn target(&mut self, i: usize, t: &Expr) {
        if !self.shared_work.contains(&i) {
            return;
        }
        match &t.kind {
            Kind::Field(o, _) => self.whole(i, &[(o, Use::Kept)]),
            Kind::Name(_) if self.field_of(i, t).is_some() => {
                self.known.insert((i, SELF));
            }
            _ => {}
        }
    }
    fn put(&mut self, i: usize, f: Field, e: &Expr) {
        if !self.is_new(i, e) {
            self.shared.insert(f);
        }
    }

    /// Expressions that are computed together, from the first call to the last use.
    fn whole(&mut self, i: usize, all: &[(&Expr, Use)]) {
        self.lent.clear();
        self.called.clear();
        for (e, how) in all {
            self.value(i, e, *how);
        }
        // somebody holds the thing of a field, and a function called at the same time changes this field
        let lent = std::mem::take(&mut self.lent);
        if lent.is_empty() || self.called.is_empty() {
            return;
        }
        let mut all: HashSet<usize> = self.called.iter().copied().collect();
        for j in self.called.clone() {
            all.extend(self.c.reach(j));
        }
        for f in lent {
            if all.iter().any(|j| self.changes[*j].contains(&f)) {
                self.shared.insert(f);
            }
        }
    }
    fn value(&mut self, i: usize, e: &Expr, how: Use) {
        let c = self.c;
        let inst = &c.insts[i];
        if let Some(f) = self.field_of(i, e) {
            match how {
                Use::Read => {}
                Use::Lent => self.lent.push(f),
                Use::Kept => {
                    self.shared.insert(f);
                }
            }
        }
        match &e.kind {
            Kind::Name(_) => match inst.vars.get(&e.id) {
                Some(VarRef::Local(k)) if how == Use::Kept => {
                    self.known.insert((i, *k));
                }
                None if inst.types.get(&e.id).is_some_and(|t| matches!(c.ty(t), Ty::Func(_))) => {
                    self.known.insert((i, SELF)); // a function of this thing, as a value
                }
                _ => {}
            },
            Kind::SelfRef if how == Use::Kept => {
                self.known.insert((i, SELF));
            }
            Kind::Field(o, _) => {
                let value = self.thing_of(i, o).is_some() && self.field_of(i, e).is_none();
                self.value(i, o, if value { Use::Kept } else { Use::Read });
            }
            Kind::Pick(t, a, b) => {
                self.value(i, t, Use::Lent);
                self.value(i, a, how);
                self.value(i, b, how);
            }
            Kind::Call(n, a) => {
                let shows = matches!(n.as_str(), "print" | "write" | "text");
                self.call(i, e, None, a, if shows { Use::Lent } else { Use::Kept });
            }
            Kind::Method(o, _, a) => self.call(i, e, Some(o), a, Use::Kept),
            Kind::CallIt(f, a) => {
                self.value(i, f, Use::Lent);
                self.call(i, e, None, a, Use::Kept);
            }
            Kind::List(v) => v.iter().for_each(|x| self.value(i, x, Use::Kept)),
            Kind::Map(v) => v.iter().for_each(|(k, x)| {
                self.value(i, k, Use::Kept);
                self.value(i, x, Use::Kept);
            }),
            Kind::Each(v, _, list, test) => {
                self.value(i, list, Use::Lent);
                if let Some(t) = test {
                    self.value(i, t, Use::Lent);
                }
                self.value(i, v, Use::Kept);
            }
            Kind::Interp(v) => v.iter().for_each(|x| self.value(i, x, Use::Lent)),
            Kind::Neg(a) | Kind::Not(a) | Kind::Parallel(a) => self.value(i, a, Use::Lent),
            Kind::And(a, b) | Kind::Or(a, b) | Kind::In(a, b) | Kind::Bin(_, a, b) | Kind::Index(a, b) => {
                self.value(i, a, Use::Lent);
                self.value(i, b, Use::Lent);
            }
            Kind::Range(a, b, s) => [Some(a), Some(b), s.as_ref()].into_iter().flatten().for_each(|x| self.value(i, x, Use::Lent)),
            Kind::SelfRef | Kind::Int(_) | Kind::Dec(_) | Kind::Bool(_) | Kind::Text(_) => {}
        }
        if how != Use::Kept && self.able[i] && !matches!(e.kind, Kind::Pick(..)) && self.is_new(i, e) {
            let small = |j: usize| matches!(c.insts[j].code, Code::Func(_)) || self.small[c.insts[j].thing.unwrap()];
            if inst.called(e.id).all(small) {
                self.short.insert((i, e.id));
                if self.returned.contains(&(i, e.id)) {
                    self.passed.extend(inst.called(e.id).map(|j| (i, j)));
                } else {
                    self.wanted.extend(inst.called(e.id));
                }
            }
        }
    }
    /// `other`: what a function that isn't in Colibri does with its values.
    fn call(&mut self, i: usize, e: &Expr, this: Option<&Expr>, a: &Args, other: Use) {
        let c = self.c;
        let inst = &c.insts[i];
        let all: Vec<usize> = inst.called(e.id).collect();
        self.called.extend(&all);
        let how = |a: &Self, j: usize, k: usize| if a.known.contains(&(j, k)) { Use::Kept } else { Use::Lent };
        if let Some(o) = this {
            let how = match inst.calls.get(&e.id) {
                Some(j) => how(self, *j, SELF),
                None => Use::Read, // a list, a text, or a thing with a function in a field
            };
            self.value(i, o, how);
        } else if inst.calls.get(&e.id).is_some_and(|j| matches!(c.insts[*j].code, Code::Func(_)) && c.insts[*j].thing.is_some() && how(self, *j, SELF) == Use::Kept) {
            self.known.insert((i, SELF)); // a function of the same thing
        }
        let given = || a.list.iter().chain(a.named.iter().map(|x| &x.1));
        let mut uses: HashMap<u32, Use> = HashMap::new();
        // the values of sort_by are functions, called with what is in the list
        let direct = !matches!(&e.kind, Kind::Method(o, ..) if self.thing_of(i, o).is_none());
        for j in all.iter().filter(|_| direct) {
            let mut kept = |x: u32, yes: bool| {
                if yes || !uses.contains_key(&x) {
                    uses.insert(x, if yes { Use::Kept } else { Use::Lent });
                }
            };
            match &c.insts[*j].code {
                Code::Func(f) => {
                    let names: Vec<(&str, bool)> = f.params.iter().map(|p| (p.name.as_str(), p.default.is_some())).collect();
                    let vals = match_args(&f.name, &names, a, e.at).unwrap();
                    vals.iter().enumerate().filter_map(|(k, v)| Some((k, v.as_ref()?))).for_each(|(k, v)| kept(v.id, how(self, *j, c.insts[*j].params[k]) == Use::Kept));
                }
                _ => {
                    let t = c.insts[*j].thing.unwrap();
                    let names: Vec<(&str, bool)> = c.things[t].fields.iter().map(|f| (f.0.as_str(), true)).collect();
                    let vals = match_args("", &names, a, e.at).unwrap();
                    for (k, v) in vals.iter().enumerate().filter_map(|(k, v)| Some((k, (*v)?))) {
                        self.put(i, (t, k), v);
                        kept(v.id, !self.can_copy(i, t, k));
                    }
                }
            }
        }
        given().for_each(|x| self.value(i, x, uses.get(&x.id).copied().unwrap_or(other)));
    }
}
