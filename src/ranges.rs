//! Between which limits each whole number of a program surely stays. An addition that can't
//! leave the 64 bits needs no check. Nothing here is a guess: what isn't sure is `ALL`.

use crate::check::*;
use crate::gen::{walk_all, Node};
use crate::syntax::*;
use std::collections::HashMap;

/// Smallest and biggest value, both possible.
pub type Range = (i64, i64);
pub const ALL: Range = (i64::MIN, i64::MAX);
/// The size of anything in memory.
pub const SIZE: Range = (0, 1 << 48);

pub fn hull(a: Range, b: Range) -> Range {
    (a.0.min(b.0), a.1.max(b.1))
}
/// Both are true. When they can't be, the line is never reached: any answer will do.
pub fn meet(a: Range, b: Range) -> Range {
    let r = (a.0.max(b.0), a.1.min(b.1));
    if r.0 > r.1 { a } else { r }
}
pub fn fits(r: (i128, i128)) -> bool {
    r.0 >= i64::MIN as i128 && r.1 <= i64::MAX as i128
}
/// The program checks what doesn't fit, so the result is always a whole number of 64 bits.
pub fn cut(r: (i128, i128)) -> Range {
    let c = |x: i128| x.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
    (c(r.0), c(r.1))
}
/// The limits of the exact result, before any check.
pub fn math(op: Op, a: Range, b: Range) -> (i128, i128) {
    let (a, b) = ((a.0 as i128, a.1 as i128), (b.0 as i128, b.1 as i128));
    let corners = |f: &dyn Fn(i128, i128) -> i128| {
        let v = [f(a.0, b.0), f(a.0, b.1), f(a.1, b.0), f(a.1, b.1)];
        (*v.iter().min().unwrap(), *v.iter().max().unwrap())
    };
    let most = a.0.abs().max(a.1.abs());
    match op {
        Op::Add => (a.0 + b.0, a.1 + b.1),
        Op::Sub => (a.0 - b.1, a.1 - b.0),
        Op::Mul => corners(&|x, y| x * y),
        Op::IDiv if b.0 > 0 || b.1 < 0 => corners(&|x, y| x.div_euclid(y) - (y < 0 && x.rem_euclid(y) != 0) as i128),
        Op::IDiv => (-most, most),
        Op::Mod if b.0 > 0 && a.0 >= 0 => (0, a.1.min(b.1 - 1)),
        Op::Mod => ((b.0 + 1).min(0), (b.1 - 1).max(0)),
        _ => (i64::MIN as i128, i64::MAX as i128),
    }
}

/// The limits of `e`, from those of what is inside it and of the variables.
pub fn value(c: &Checker, inst: usize, e: &Expr, inside: &mut dyn FnMut(&Expr) -> Range, var: &dyn Fn(VarRef) -> Range, back: &dyn Fn(usize) -> Range) -> Range {
    let i = &c.insts[inst];
    if i.types.get(&e.id).is_none_or(|t| c.ty(t) != Ty::Int) {
        return ALL;
    }
    // a call of a value: only when it can be one function, it is like any other call
    if let Some(all) = i.values.get(&e.id) {
        return if let [(_, f)] = &all[..] { back(*f) } else { ALL };
    }
    match &e.kind {
        Kind::Int(v) => (*v, *v),
        Kind::Neg(a) => match a.kind {
            Kind::Int(v) => (-v, -v),
            _ => cut(math(Op::Sub, (0, 0), inside(a))),
        },
        Kind::Name(_) => i.vars.get(&e.id).map_or(ALL, |v| var(*v)),
        Kind::Bin(op, a, b) => cut(math(*op, inside(a), inside(b))),
        Kind::Pick(_, a, b) => hull(inside(a), inside(b)),
        Kind::Field(o, n) if n == "length" && !matches!(i.types.get(&o.id).map(|t| c.ty(t)), Some(Ty::Thing(_))) => SIZE,
        Kind::Call(..) | Kind::Method(..) if i.calls.contains_key(&e.id) => back(i.calls[&e.id]),
        Kind::Method(_, n, _) => match n.as_str() {
            "length" => SIZE,
            "find" => (-1, SIZE.1),
            _ => ALL,
        },
        Kind::Call(n, a) => match (n.as_str(), a.list.len()) {
            ("len", _) => SIZE,
            ("min" | "max", 2..) => {
                let all: Vec<Range> = a.list.iter().map(inside).collect();
                let pick = |f: fn(i64, i64) -> i64| all.iter().copied().reduce(|x, y| (f(x.0, y.0), f(x.1, y.1))).unwrap();
                if n == "min" { pick(i64::min) } else { pick(i64::max) }
            }
            ("abs", _) => match inside(&a.list[0]) {
                r if r.0 >= 0 => r,
                r if r.1 <= 0 => cut((-(r.1 as i128), -(r.0 as i128))),
                r => (0, cut((0, -(r.0 as i128))).1.max(r.1)),
            },
            ("round" | "floor" | "ceil", 1) => inside(&a.list[0]),
            ("random", 2) => {
                let (x, y) = (inside(&a.list[0]), inside(&a.list[1]));
                hull(x, y)
            }
            _ => ALL,
        },
        _ => ALL,
    }
}

/// The variable of a loop over `list`: `n` is its place among the names of the loop.
pub fn turn(c: &Checker, inst: usize, list: &Expr, n: usize, names: usize, inside: &mut dyn FnMut(&Expr) -> Range) -> Range {
    if let Kind::Range(a, z, _) = &list.kind {
        return hull(inside(a), inside(z));
    }
    match c.insts[inst].types.get(&list.id).map(|t| c.ty(t)) {
        Some(Ty::List(_) | Ty::Text) if names == 2 && n == 0 => SIZE,
        _ => ALL,
    }
}

/// `x += e` and `x = x + e`: how much it adds. The bool is true for a subtraction.
pub fn step<'a>(target: &Expr, op: Option<Op>, e: &'a Expr, vars: &HashMap<u32, VarRef>) -> Option<(&'a Expr, bool)> {
    match (op, &e.kind) {
        (Some(Op::Add), _) => Some((e, false)),
        (Some(Op::Sub), _) => Some((e, true)),
        (None, Kind::Bin(op @ (Op::Add | Op::Sub), a, b))
            if matches!(a.kind, Kind::Name(_)) && vars.contains_key(&a.id) && vars.get(&a.id) == vars.get(&target.id) =>
        {
            Some((b, *op == Op::Sub))
        }
        _ => None,
    }
}

/// What gives a value to a variable, or to the result of a function.
enum Gives<'a> {
    Value(&'a Expr),
    /// `x += e`, `x = x + e`: the bool is true for a subtraction
    Step(&'a Expr, bool),
    Change(Op, &'a Expr),
    Turn(&'a Expr, usize, usize),
    Limits(Range),
}
/// A function and its variable, or None for its result.
type Key = (usize, Option<usize>);

/// What is true for each variable during the whole life of the program.
pub struct Ranges(HashMap<Key, Range>);

impl Ranges {
    pub fn new(c: &Checker) -> Ranges {
        let prog = c.program();
        let mut gives: HashMap<Key, Vec<(usize, Gives)>> = HashMap::new();
        walk_all(c, &prog, &mut |n, node| find(c, n, node, &mut |k, g| gives.entry(k).or_default().push((n, g))));
        // Starts from "anything is possible", so every round is true, and closer than the one before.
        let mut known = Ranges(HashMap::new());
        for _ in 0..6 {
            let next = gives.iter().map(|(k, g)| (*k, known.closer(c, *k, g))).collect();
            if known.0 == next {
                break;
            }
            known.0 = next;
        }
        known
    }
    fn closer(&self, c: &Checker, k: Key, gives: &[(usize, Gives)]) -> Range {
        let old = self.get(k);
        // a variable of the main program can be read by a function before it gets its value
        let zero = k.1.is_some_and(|i| k.0 == 0 && c.shared.contains(&i));
        let (mut low, mut high) = if zero { (Some(0), Some(0)) } else { (None, None) };
        for (n, g) in gives {
            let (r, down, up) = match g {
                Gives::Value(e) => (self.of(c, *n, e), true, true),
                Gives::Step(e, minus) => {
                    // what only goes up never goes below where it started
                    let s = self.of(c, *n, e);
                    let s = if *minus { cut(math(Op::Sub, (0, 0), s)) } else { s };
                    (cut(math(Op::Add, old, s)), s.0 < 0, s.1 > 0)
                }
                Gives::Change(op, e) => (cut(math(*op, old, self.of(c, *n, e))), true, true),
                Gives::Turn(list, i, names) => (turn(c, *n, list, *i, *names, &mut |e| self.of(c, *n, e)), true, true),
                Gives::Limits(r) => (*r, true, true),
            };
            if down {
                low = Some(low.map_or(r.0, |x: i64| x.min(r.0)));
            }
            if up {
                high = Some(high.map_or(r.1, |x: i64| x.max(r.1)));
            }
        }
        meet(old, (low.unwrap_or(ALL.0), high.unwrap_or(ALL.1)))
    }
    fn get(&self, k: Key) -> Range {
        self.0.get(&k).copied().unwrap_or(ALL)
    }
    pub fn var(&self, inst: usize, v: VarRef) -> Range {
        match v {
            VarRef::Local(i) => self.get((inst, Some(i))),
            VarRef::Global(i) => self.get((0, Some(i))),
            VarRef::Field => ALL,
        }
    }
    pub fn result(&self, inst: usize) -> Range {
        self.get((inst, None))
    }
    /// The limits of a value, wherever it is in the function.
    pub fn of(&self, c: &Checker, inst: usize, e: &Expr) -> Range {
        value(c, inst, e, &mut |e| self.of(c, inst, e), &|v| self.var(inst, v), &|i| self.result(i))
    }
}

fn find<'a>(c: &'a Checker, n: usize, node: Node<'a>, give: &mut dyn FnMut(Key, Gives<'a>)) {
    let inst = &c.insts[n];
    let key = |id: &u32| match inst.vars.get(id) {
        Some(VarRef::Local(i)) => Some((n, Some(*i))),
        Some(VarRef::Global(i)) => Some((0, Some(*i))),
        _ => None,
    };
    let whole = |e: &Expr| inst.types.get(&e.id).is_some_and(|t| c.ty(t) == Ty::Int);
    let mut turns = |names: &'a [(String, u32)], list: &'a Expr| {
        for (i, x) in names.iter().enumerate() {
            if let Some(k) = key(&x.1) {
                give(k, Gives::Turn(list, i, names.len()));
            }
        }
    };
    match node {
        Node::Stmt(Stmt { kind: Do::Assign(l, r), .. }) => {
            for (t, e) in l.iter().zip(r) {
                let Some(k) = key(&t.id) else { continue };
                give(k, step(t, None, e, &inst.vars).filter(|_| whole(e)).map_or(Gives::Value(e), |s| Gives::Step(s.0, s.1)));
            }
        }
        Node::Stmt(Stmt { kind: Do::Change(t, op, e), .. }) => {
            let Some(k) = key(&t.id) else { return };
            match step(t, Some(*op), e, &inst.vars) {
                _ if !whole(e) => give(k, Gives::Limits(ALL)),
                Some(s) => give(k, Gives::Step(s.0, s.1)),
                None => give(k, Gives::Change(*op, e)),
            }
        }
        Node::Stmt(Stmt { kind: Do::Return(Some(e)), .. }) => give((n, None), Gives::Value(e)),
        Node::Stmt(Stmt { kind: Do::For(names, list, _), .. }) => turns(names, list),
        Node::Expr(Expr { kind: Kind::Each(_, names, list, _), .. }) => turns(names, list),
        Node::Expr(e @ Expr { kind: Kind::Call(_, a) | Kind::Method(_, _, a) | Kind::CallIt(_, a), .. }) => {
            let several = inst.values.get(&e.id).map_or(&[][..], |v| &v[..]);
            let sorts = matches!(&e.kind, Kind::Method(_, n, _) if n == "sort_by"); // its values are not written anywhere
            if several.len() > 1 || sorts {
                for (_, to) in several {
                    c.insts[*to].params.iter().for_each(|p| give((*to, Some(*p)), Gives::Limits(ALL)));
                }
                return;
            }
            let Some(to) = inst.called(e.id).next() else { return };
            let Code::Func(f) = &c.insts[to].code else { return };
            let names: Vec<(&str, bool)> = f.params.iter().map(|p| (p.name.as_str(), p.default.is_some())).collect();
            for (i, v) in match_args(&f.name, &names, a, e.at).unwrap().into_iter().enumerate() {
                let g = match (v, f.params[i].default.as_ref().map(|d| &d.kind)) {
                    _ if c.ty(&c.insts[to].args[i]) != Ty::Int => Gives::Limits(ALL),
                    (Some(v), _) => Gives::Value(v),
                    (None, Some(Kind::Int(d))) => Gives::Limits((*d, *d)),
                    _ => Gives::Limits(ALL),
                };
                give((to, Some(c.insts[to].params[i])), g);
            }
        }
        _ => {}
    }
}
