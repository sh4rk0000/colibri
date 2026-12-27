//! A program as a tree of blocks, and back: what Blockibri (the folder `blocks`) shows and changes.
//! The tree comes from the real parser. Each line also keeps its own text, so what nobody touched
//! comes back letter for letter; the page forgets that text when it changes the line.

use crate::syntax::{self, Args, Do, Expr, Func, Kind, Op, Pos, Res, Stmt, Tok};
use std::path::Path;

/// `kind` says what the others mean, for example `for`: `names` are its variables, `args` holds
/// the list, `body` the lines inside. `next` holds the `else` and the `catch`, or the cases of a `match`.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Node {
    pub id: u32,
    pub kind: String,
    pub text: String,
    pub args: Vec<Node>,
    pub names: Vec<String>,
    pub body: Vec<Node>,
    pub next: Vec<Node>,
    /// the comment at the end of the line, and its column
    pub note: String,
    pub at: u32,
    /// comments in the middle of a line that is cut in several
    pub inner: Vec<String>,
    /// comments just above an `else` or a `catch`
    pub over: Vec<String>,
    /// the line as it was written, and its column
    pub src: String,
    pub col: u32,
    /// an empty line comes before
    pub gap: bool,
    /// what is inside is on the same line
    pub one: bool,
    /// a text between """
    pub long: bool,
}

fn node(kind: &str, text: impl Into<String>, args: Vec<Node>) -> Node {
    Node { kind: kind.into(), text: text.into(), args, ..Default::default() }
}

/// A line that does nothing, for a block with nothing inside.
const EMPTY: &str = "pass";
/// The same for a thing.
const EMPTY_THING: &str = "empty = true  # nothing here yet";

// ------------------------------------------------------------------ text -> tree

struct Note {
    text: String,
    from: usize,
    line: usize,
    col: u32,
    alone: bool,
}
/// A line of the program, even when it is written on several.
struct Row {
    from: usize,
    to: usize,
}
struct Reader {
    src: Vec<char>,
    /// where each line starts
    lines: Vec<usize>,
    rows: Vec<Row>,
    row: usize,
    notes: Vec<Note>,
    note: usize,
}

/// The tree of a program that has no mistake in its form, as JSON.
pub fn read(text: &str) -> Res<String> {
    let mut out = String::from("[");
    for (i, n) in nodes(text)?.iter().enumerate() {
        out += if i > 0 { "," } else { "" };
        show(n, &mut out);
    }
    Ok(out + "]")
}

pub fn nodes(text: &str) -> Res<Vec<Node>> {
    let mut files = syntax::Files::default();
    let tree = syntax::parse_alone(&mut files, Path::new("program.coli"), text)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let words = syntax::words(text)?;
    let src: Vec<char> = text.chars().collect();
    let mut lines = vec![0];
    lines.extend(src.iter().enumerate().filter(|(_, c)| **c == '\n').map(|(i, _)| i + 1));
    let mut r = Reader { src, lines, rows: vec![], row: 0, notes: vec![], note: 0 };
    r.cut(&words);

    enum Top<'a> {
        Func(&'a Func),
        Thing(&'a syntax::Thing),
        Line(&'a Stmt),
        Import(usize),
    }
    let mut all: Vec<(usize, Top)> = vec![];
    all.extend(tree.funcs.iter().map(|f| (r.row_at(f.at), Top::Func(f))));
    all.extend(tree.things.iter().map(|t| (r.row_at(t.at), Top::Thing(t))));
    all.extend(tree.main.iter().map(|s| (r.row_at(s.at), Top::Line(s))));
    // the tree doesn't hold the imports: they are the words `import` and `use` that no line above has
    for (i, row) in r.rows.iter().enumerate() {
        let left = row.from == 0 || r.src[row.from - 1] == '\n';
        let word: String = r.src[row.from..row.to].iter().take_while(|c| c.is_alphabetic()).collect();
        if left && (word == "import" || word == "use") && !all.iter().any(|a| a.0 == i) {
            all.push((i, Top::Import(i)));
        }
    }
    all.sort_by_key(|a| a.0);
    let mut out = vec![];
    for (_, what) in all {
        r.notes_before(&mut out, 0);
        let n = match what {
            Top::Func(f) => r.func(f),
            Top::Thing(t) => r.thing(t),
            Top::Line(s) => r.line(s),
            Top::Import(i) => {
                let row = &r.rows[i];
                let line: String = r.src[row.from..row.to].iter().collect();
                let (word, rest) = line.split_at(line.find(|c: char| !c.is_alphabetic()).unwrap_or(line.len()));
                let (from, _) = (row.from, row.to);
                let mut n = node(word, rest.trim(), vec![]);
                r.head(&mut n, from, None);
                n
            }
        };
        out.push(n);
    }
    r.notes_before(&mut out, 0);
    Ok(out)
}

impl Reader {
    /// Finds the lines and the comments.
    fn cut(&mut self, words: &[(Tok, usize, usize)]) {
        let mut pos = 0;
        let mut open = false; // are we in the middle of a line?
        for (tok, from, to) in words {
            while pos < *from {
                if self.src[pos] != '#' {
                    pos += 1;
                    continue;
                }
                let end = self.src[pos..].iter().position(|c| *c == '\n').map_or(self.src.len(), |n| pos + n);
                let text: String = self.src[pos..end].iter().collect();
                let line = self.line_of(pos);
                let alone = self.src[self.lines[line]..pos].iter().all(|c| c.is_whitespace());
                self.notes.push(Note { text: text.trim_end().into(), from: pos, line, col: self.column(pos), alone });
                pos = end;
            }
            if matches!(tok, Tok::Line | Tok::End) {
                open = false;
            } else if from < to {
                if !open {
                    self.rows.push(Row { from: *from, to: *to });
                }
                self.rows.last_mut().unwrap().to = *to;
                open = true;
            }
            pos = pos.max(*to);
        }
    }
    fn line_of(&self, pos: usize) -> usize {
        self.lines.partition_point(|l| *l <= pos) - 1
    }
    fn place(&self, at: Pos) -> usize {
        self.lines[at.line as usize - 1] + at.col as usize - 1
    }
    fn row_at(&self, at: Pos) -> usize {
        let p = self.place(at);
        self.rows.partition_point(|r| r.from <= p) - 1
    }
    /// The column where `pos` is seen: tabs go up to the next multiple of 4.
    fn column(&self, pos: usize) -> u32 {
        let start = self.lines[self.line_of(pos)];
        self.src[start..pos].iter().fold(0, |w, c| if *c == '\t' { (w / 4 + 1) * 4 } else { w + 1 })
    }
    fn gap(&self, line: usize) -> bool {
        line > 0 && self.src[self.lines[line - 1]..self.lines[line]].iter().all(|c| c.is_whitespace())
    }

    /// The comments before the next line, those that start at this column or after. Lines of comments
    /// that follow each other are one block.
    fn notes_before(&mut self, out: &mut Vec<Node>, col: u32) {
        let stop = self.rows.get(self.row).map_or(usize::MAX, |r| r.from);
        let mut above = None;
        while let Some(c) = self.notes.get(self.note).filter(|c| c.from < stop && c.col >= col) {
            match out.last_mut().filter(|_| above == Some((c.line.max(1) - 1, c.col))) {
                Some(n) => n.text += &format!("\n{}", c.text),
                None => {
                    let at = if c.col > col { c.col } else { 0 };
                    out.push(Node { gap: self.gap(c.line), at, ..node("note", c.text.clone(), vec![]) });
                }
            }
            above = Some((c.line, c.col));
            self.note += 1;
        }
    }

    /// What all the lines have: their own text, their comments. `inside` is the first line inside.
    fn head(&mut self, n: &mut Node, from: usize, inside: Option<Pos>) {
        let r = self.rows.partition_point(|r| r.from <= from) - 1;
        let (row_from, row_to) = (self.rows[r].from, self.rows[r].to);
        let stop = inside.map(|p| self.place(p)).filter(|p| *p < row_to);
        n.one = stop.is_some();
        n.src = self.src[from..stop.unwrap_or(row_to)].iter().collect::<String>().trim_end().into();
        n.col = self.column(from);
        if from > row_from {
            return; // already done with the start of this line
        }
        n.gap = self.gap(self.line_of(from));
        self.row = r + 1;
        while let Some(c) = self.notes.get(self.note).filter(|c| c.from < row_to) {
            n.inner.push(c.text.clone());
            self.note += 1;
        }
        let last = self.line_of(row_to.max(1) - 1);
        if let Some(c) = self.notes.get(self.note).filter(|c| !c.alone && c.line == last) {
            (n.note, n.at) = (c.text.clone(), c.col);
            self.note += 1;
        }
    }

    fn body(&mut self, list: &[Stmt]) -> Vec<Node> {
        let mut out = vec![];
        let from = list.first().map(|s| s.at);
        self.inside(&mut out, from, |r, out| {
            for s in list {
                let from = r.place(s.at);
                if r.rows[r.rows.partition_point(|x| x.from <= from) - 1].from == from {
                    r.notes_before(out, 0); // not for `else: x`, where the next comment is below
                }
                let n = r.line(s);
                out.push(n);
            }
        });
        if let [n] = &out[..] {
            if n.kind == EMPTY && n.note.is_empty() && !n.gap {
                out.clear();
            }
        }
        out
    }
    /// The lines of a block, then the comments below that are at least as far to the right.
    fn inside(&mut self, out: &mut Vec<Node>, first: Option<Pos>, fill: impl FnOnce(&mut Self, &mut Vec<Node>)) {
        let from = first.map_or(0, |p| self.place(p));
        let row = self.rows.partition_point(|r| r.from <= from) - 1;
        let (new_line, col) = (self.rows[row].from == from, self.column(from));
        fill(self, out);
        if new_line {
            self.notes_before(out, col);
            for n in out.iter_mut().filter(|n| n.kind == "note" && n.at <= col) {
                n.at = 0;
            }
        }
    }

    /// The word `else` or `catch` that these lines are under.
    fn above(&self, first: Pos) -> usize {
        let p = self.place(first);
        let r = self.rows.partition_point(|r| r.from <= p) - 1;
        self.rows[if self.rows[r].from == p { r - 1 } else { r }].from
    }

    fn line(&mut self, s: &Stmt) -> Node {
        let from = self.place(s.at);
        let simple = |k: &str, args| node(k, "", args);
        let (mut n, body): (Node, &[Stmt]) = match &s.kind {
            Do::Expr(e) => (self.expr(e), &[]),
            Do::Assign(l, r) if l.len() == 1 => (simple("set", vec![self.expr(&l[0]), self.expr(&r[0])]), &[]),
            Do::Assign(l, r) => (simple("swap", l.iter().chain(r).map(|e| self.expr(e)).collect()), &[]),
            Do::Change(t, op, v) => (node("change", format!("{}=", sign(*op)), vec![self.expr(t), self.expr(v)]), &[]),
            Do::If(c, yes, _) => (simple("if", vec![self.expr(c)]), yes),
            Do::While(c, b) => (simple("while", vec![self.expr(c)]), b),
            Do::Repeat(t, b) => (simple("repeat", t.iter().map(|e| self.expr(e)).collect()), b),
            Do::For(names, list, b) => (Node { names: names.iter().map(|x| x.0.clone()).collect(), ..simple("for", vec![self.expr(list)]) }, b),
            Do::Return(v) => (simple("return", v.iter().map(|e| self.expr(e)).collect()), &[]),
            Do::Break => (simple("break", vec![]), &[]),
            Do::Continue => (simple("continue", vec![]), &[]),
            Do::Pass => (simple("pass", vec![]), &[]),
            Do::Match(what, ..) => (simple("match", vec![self.expr(what)]), &[]),
            Do::Global(names) => (Node { names: names.clone(), ..simple("global", vec![]) }, &[]),
            Do::Try(b, _, _) => (simple("try", vec![]), b),
        };
        self.head(&mut n, from, body.first().map(|s| s.at));
        if !body.is_empty() {
            n.body = self.body(body);
        }
        match &s.kind {
            Do::If(_, _, no) => self.elses(no, &mut n),
            Do::Try(_, name, b) => {
                let name = name.as_ref().map_or(String::new(), |x| x.0.clone());
                self.more(node("catch", name, vec![]), self.above(b[0].at), b, &mut n);
            }
            Do::Match(_, cases, other) => {
                for c in cases {
                    let from = self.rows[self.row_at(c.values[0].at)].from;
                    self.more(node("case", "", self.list(&c.values)), from, &c.body, &mut n);
                }
                if let Some(b) = other {
                    self.more(node("else", "", vec![]), self.above(b[0].at), b, &mut n);
                }
            }
            _ => {}
        }
        n
    }
    fn elses(&mut self, no: &[Stmt], n: &mut Node) {
        let Some(first) = no.first() else { return };
        if let Do::If(c, yes, rest) = &first.kind {
            let word: String = self.src[self.place(first.at)..].iter().take(4).collect();
            if word == "elif" || word == "else" {
                self.more(node("elif", "", vec![self.expr(c)]), self.place(first.at), yes, n);
                return self.elses(rest, n);
            }
        }
        self.more(node("else", "", vec![]), self.above(first.at), no, n);
    }
    fn more(&mut self, mut part: Node, from: usize, body: &[Stmt], n: &mut Node) {
        let mut over = vec![];
        self.notes_before(&mut over, 0);
        self.head(&mut part, from, Some(body[0].at));
        part.gap |= over.iter().any(|n| n.gap);
        part.over = over.iter().flat_map(|n| n.text.split('\n')).map(|t| t.to_string()).collect();
        part.body = self.body(body);
        n.next.push(part);
    }

    fn func(&mut self, f: &Func) -> Node {
        let mut n = node("func", f.name.clone(), vec![]);
        n.names = f.params.iter().map(|p| p.name.clone()).collect();
        n.args = f.params.iter().filter_map(|p| p.default.as_ref()).map(|e| self.expr(e)).collect();
        let from = self.rows[self.row_at(f.at)].from;
        self.head(&mut n, from, Some(f.body[0].at));
        n.body = self.body(&f.body);
        n
    }
    fn thing(&mut self, t: &syntax::Thing) -> Node {
        let mut n = node("thing", t.name.clone(), vec![]);
        let from = self.rows[self.row_at(t.at)].from;
        self.head(&mut n, from, None);
        enum In<'a> {
            Has(&'a (String, Pos, Expr)),
            Func(&'a Func),
        }
        let mut all: Vec<(usize, In)> = t.fields.iter().map(|f| (self.row_at(f.1), In::Has(f))).collect();
        all.extend(t.methods.iter().map(|f| (self.row_at(f.at), In::Func(f))));
        all.sort_by_key(|a| a.0);
        let first = self.rows[all[0].0].from;
        let col = self.column(first);
        for (_, what) in all {
            self.notes_before(&mut n.body, 0);
            let inside = match what {
                In::Func(f) => self.func(f),
                In::Has((name, at, value)) => {
                    let mut h = node("has", name.clone(), vec![self.expr(value)]);
                    self.head(&mut h, self.place(*at), None);
                    h
                }
            };
            n.body.push(inside);
        }
        self.notes_before(&mut n.body, col);
        for c in n.body.iter_mut().filter(|c| c.kind == "note" && c.at <= col) {
            c.at = 0;
        }
        n
    }

    fn list(&self, v: &[Expr]) -> Vec<Node> {
        v.iter().map(|e| self.expr(e)).collect()
    }
    fn call(&self, kind: &str, name: &str, first: Option<&Expr>, a: &Args) -> Node {
        let mut n = node(kind, name, first.into_iter().chain(&a.list).chain(a.named.iter().map(|x| &x.1)).map(|e| self.expr(e)).collect());
        if !a.named.is_empty() {
            n.names = vec![String::new(); n.args.len() - a.named.len()];
            n.names.extend(a.named.iter().map(|x| x.0.clone()));
        }
        n
    }
    /// The digits as they were written, like 1_000 or 0.50.
    fn digits(&self, at: Pos) -> String {
        let s = &self.src[self.place(at)..];
        let mut i = 0;
        while let Some(c) = s.get(i) {
            let next = |n: usize| s.get(i + n).copied().unwrap_or(' ');
            let sign = matches!(c, '+' | '-') && i > 0 && matches!(s[i - 1], 'e' | 'E') && next(1).is_ascii_digit();
            if !(c.is_ascii_digit() || *c == '_' || matches!(c, 'e' | 'E') || *c == '.' && next(1).is_ascii_digit() || sign) {
                break;
            }
            i += 1;
        }
        s[..i].iter().collect()
    }
    fn expr(&self, e: &Expr) -> Node {
        let x = |e: &Expr| self.expr(e);
        let long = |n: Node| {
            let p = self.place(e.at);
            Node { long: self.src[p..].starts_with(&['"'; 3]) || self.src[p..].starts_with(&['\''; 3]), ..n }
        };
        match &e.kind {
            Kind::Int(_) | Kind::Dec(_) => node("number", self.digits(e.at), vec![]),
            Kind::Bool(b) => node("bool", b.to_string(), vec![]),
            Kind::Text(t) => long(node("text", t.clone(), vec![])),
            Kind::Interp(parts) => {
                let part = |p: &Expr| match &p.kind {
                    Kind::Text(t) if p.at == e.at => node("part", t.clone(), vec![]),
                    _ => x(p),
                };
                long(node("join", "", parts.iter().map(part).collect()))
            }
            Kind::Name(n) => node("name", n.clone(), vec![]),
            Kind::SelfRef => node("self", "", vec![]),
            Kind::List(v) => node("list", "", self.list(v)),
            Kind::Map(v) => node("map", "", v.iter().flat_map(|(k, v)| [x(k), x(v)]).collect()),
            Kind::Neg(a) if matches!(a.kind, Kind::Int(_) | Kind::Dec(_)) => node("number", format!("-{}", self.digits(a.at)), vec![]),
            Kind::Neg(a) => node("minus", "", vec![x(a)]),
            Kind::Not(a) => match &a.kind {
                Kind::In(l, r) if a.at == e.at => node("op", "not in", vec![x(l), x(r)]),
                _ => node("not", "", vec![x(a)]),
            },
            // 1 < x < 10 is 1 < x and x < 10, where both signs are at the same place
            Kind::And(l, r) if r.at == e.at => {
                let mut n = x(l);
                if n.kind != "chain" {
                    n = Node { names: vec![n.text], ..node("chain", "", n.args) };
                }
                let r = x(r);
                n.names.push(r.text);
                n.args.push(r.args.into_iter().nth(1).unwrap());
                n
            }
            Kind::And(l, r) => node("op", "and", vec![x(l), x(r)]),
            Kind::Or(l, r) => node("op", "or", vec![x(l), x(r)]),
            Kind::In(l, r) => node("op", "in", vec![x(l), x(r)]),
            Kind::Bin(op, l, r) => node("op", sign(*op), vec![x(l), x(r)]),
            Kind::Range(a, b, step) => node("to", "", [a, b].into_iter().chain(step).map(|e| x(e)).collect()),
            Kind::Call(n, a) => self.call("call", n, None, a),
            Kind::Method(o, n, a) => self.call("method", n, Some(o), a),
            Kind::CallIt(f, a) => self.call("invoke", "", Some(f), a),
            Kind::Field(o, n) => node("dot", n.clone(), vec![x(o)]),
            Kind::Index(o, i) => node("at", "", vec![x(o), x(i)]),
            Kind::Pick(t, a, b) => node("pick", "", vec![x(t), x(a), x(b)]),
            Kind::Each(v, names, list, test) => {
                Node { names: names.iter().map(|n| n.0.clone()).collect(), ..node("each", "", [v, list].into_iter().chain(test).map(|e| x(e)).collect()) }
            }
            Kind::Parallel(e) => node("parallel", "", vec![x(e)]),
        }
    }
}

fn sign(op: Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Sub => "-",
        Op::Mul => "*",
        Op::Div => "/",
        Op::IDiv => "//",
        Op::Mod => "%",
        Op::Pow => "**",
        Op::Eq => "==",
        Op::Ne => "!=",
        Op::Lt => "<",
        Op::Le => "<=",
        Op::Gt => ">",
        Op::Ge => ">=",
    }
}

// ------------------------------------------------------------------ tree -> text

/// Longer lines are cut, when they hold a list.
const WIDE: usize = 96;

struct Writer {
    lines: Vec<String>,
    /// which line each block starts on
    places: Vec<(u32, usize)>,
}

/// The tidy program of a tree, and the line of each block: {"text": "...", "lines": [[id, line], ...]}
pub fn write(json: &str) -> Result<String, String> {
    let (text, places) = text(&parse(json)?);
    let places: Vec<String> = places.iter().map(|(id, l)| format!("[{id},{l}]")).collect();
    let mut out = String::from("{\"text\":");
    quote(&text, &mut out);
    Ok(out + ",\"lines\":[" + &places.join(",") + "]}")
}

pub fn text(tree: &[Node]) -> (String, Vec<(u32, usize)>) {
    let mut w = Writer { lines: vec![], places: vec![] };
    w.body(tree, 0);
    let rough = w.lines.iter().map(|l| format!("{l}\n")).collect::<String>();
    let Some(tidy) = crate::tidy::text(&rough) else { return (rough, w.places) };
    // only empty lines came or went
    let full = |t: &str| t.split('\n').enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(i, _)| i + 1).collect::<Vec<_>>();
    let (old, new) = (full(&rough), full(&tidy));
    let places = w.places.iter().map(|(id, l)| (*id, old.binary_search(l).ok().and_then(|i| new.get(i)).copied().unwrap_or(*l)));
    (tidy, places.collect())
}

impl Writer {
    fn body(&mut self, list: &[Node], indent: usize) {
        for n in list {
            self.line(n, indent);
        }
    }

    fn line(&mut self, n: &Node, indent: usize) {
        let pad = " ".repeat(indent);
        if n.gap && !self.lines.is_empty() {
            self.lines.push(String::new());
        }
        if n.kind == "note" || n.kind == "code" {
            let at = if n.kind == "note" { indent.max(n.at as usize) } else { indent };
            self.place(n);
            for l in n.text.split('\n') {
                let mark = if n.kind == "note" && !l.starts_with('#') { "# " } else { "" };
                self.push(format!("{}{mark}{l}", " ".repeat(at)));
            }
            return;
        }
        let mut head = if n.src.is_empty() { self.head(n, indent) } else { moved(&n.src, n.col as usize, indent) };
        for c in n.over.iter().chain(if n.src.is_empty() { &n.inner[..] } else { &[] }) {
            self.push(format!("{pad}{c}"));
        }
        self.place(n);
        let holds = matches!(n.kind.as_str(), "if" | "elif" | "else" | "while" | "repeat" | "for" | "func" | "thing" | "try" | "catch" | "case");
        let mut inside = &n.body[..];
        if let ([s], true) = (inside, n.one) {
            if s.body.is_empty() && s.next.is_empty() && s.note.is_empty() && !matches!(s.kind.as_str(), "note" | "code" | "func" | "thing" | "if" | "while" | "repeat" | "for" | "try" | "match") {
                self.place(s);
                let line = if s.src.is_empty() { self.head(s, indent) } else { s.src.clone() };
                head = format!("{}: {line}", head.trim_end_matches([':', ' ']));
                inside = &[];
            }
        }
        let mut whole = !n.body.is_empty() && inside.is_empty();
        if n.body.is_empty() && n.one && holds && n.kind != "thing" {
            head = format!("{}: {EMPTY}", head.trim_end_matches([':', ' ']));
            whole = true;
        }
        let mut line = pad + &head;
        if !n.note.is_empty() {
            let end = line.rsplit('\n').next().unwrap().chars().count();
            line += &" ".repeat(if n.at as usize > end { n.at as usize - end } else { 2 });
            line += if n.note.starts_with('#') { "" } else { "# " };
            line += &n.note.replace('\n', " ");
        }
        self.push(line);
        if !inside.iter().any(|s| s.kind != "note") && holds && !whole {
            self.body(inside, indent + 4);
            self.push(" ".repeat(indent + 4) + if n.kind == "thing" { EMPTY_THING } else { EMPTY });
        } else {
            self.body(inside, indent + 4);
        }
        if n.kind != "match" {
            return self.body(&n.next, indent);
        }
        if !n.next.iter().any(|c| c.kind == "case") {
            self.push(format!("{}0: {EMPTY}", " ".repeat(indent + 4))); // a match needs a value
        }
        self.body(&n.next, indent + 4);
    }
    fn place(&mut self, n: &Node) {
        self.places.push((n.id, self.lines.len() + 1));
    }
    fn push(&mut self, text: String) {
        self.lines.extend(text.split('\n').map(|l| l.to_string()));
    }

    /// The line itself, without what is inside.
    fn head(&self, n: &Node, indent: usize) -> String {
        let flat = head(n, &|e| expr(e, 0));
        if flat.split('\n').all(|l| l.chars().count() + indent <= WIDE) {
            return flat;
        }
        head(n, &|e| wide(e, indent))
    }
}

/// `last` writes the value at the end, the one that can be long.
fn head(n: &Node, last: &dyn Fn(&Node) -> String) -> String {
    let e = |i: usize| n.args.get(i).map_or("0".into(), |a| expr(a, 0));
    let l = |i: usize| n.args.get(i).map_or("0".into(), last);
    match n.kind.as_str() {
        "set" => format!("{} = {}", e(0), l(1)),
        "swap" => {
            let half = |r: &[Node]| r.iter().map(|a| expr(a, 0)).collect::<Vec<_>>().join(", ");
            let (a, b) = n.args.split_at(n.args.len() / 2);
            format!("{} = {}", half(a), half(b))
        }
        "change" => format!("{} {} {}", e(0), n.text, l(1)),
        "if" | "while" | "match" => format!("{} {}", n.kind, e(0)),
        "case" if n.args.is_empty() => "0".into(),
        "case" => n.args.iter().map(|a| expr(a, 0)).collect::<Vec<_>>().join(", "),
        "elif" => format!("else if {}", e(0)),
        "repeat" if n.args.is_empty() => "repeat".into(),
        "repeat" => format!("repeat {}", e(0)),
        "for" => format!("for {} in {}", n.names.join(", "), e(0)),
        "return" if n.args.is_empty() => "return".into(),
        "return" => format!("return {}", l(0)),
        "global" => format!("global {}", n.names.join(", ")),
        "catch" if n.text.is_empty() => "catch".into(),
        "catch" | "thing" | "import" | "use" => format!("{} {}", n.kind, n.text),
        "has" => format!("{} = {}", n.text, l(0)),
        "func" => {
            let bare = n.names.len().saturating_sub(n.args.len());
            let param = |(i, p): (usize, &String)| if i < bare { p.clone() } else { format!("{p} = {}", e(i - bare)) };
            format!("func {}({})", n.text, n.names.iter().enumerate().map(param).collect::<Vec<_>>().join(", "))
        }
        "break" | "continue" | "pass" | "else" | "try" => n.kind.clone(),
        _ => last(n),
    }
}

/// A long list, with its values on several lines.
fn wide(n: &Node, indent: usize) -> String {
    let (open, close, from) = match n.kind.as_str() {
        "list" => ("[".to_string(), "]", 0),
        "map" => ("{".to_string(), "}", 0),
        "call" => (format!("{}(", n.text), ")", 0),
        "method" => (format!("{}.{}(", n.args.first().map_or(String::new(), |a| expr(a, 10)), n.text), ")", 1),
        _ => return expr(n, 0),
    };
    let items = if n.kind == "map" { pairs(n) } else { values(n, from) };
    if items.is_empty() {
        return expr(n, 0);
    }
    let pad = " ".repeat(indent + 4);
    let short = items.iter().all(|i| i.chars().count() < 12);
    let mut out = open;
    let mut size = WIDE; // starts a new line
    for (i, item) in items.iter().enumerate() {
        let len = item.chars().count() + 2;
        if !short || size + len > WIDE {
            out += &format!("\n{pad}");
            size = pad.len();
        } else {
            out += " ";
        }
        out += item;
        out += if i + 1 < items.len() { "," } else { "" };
        size += len;
    }
    format!("{out}\n{}{close}", " ".repeat(indent))
}

fn values(n: &Node, from: usize) -> Vec<String> {
    let name = |i: usize| n.names.get(i).filter(|x| !x.is_empty()).map_or(String::new(), |x| format!("{x} = "));
    n.args.iter().enumerate().skip(from).map(|(i, a)| name(i) + &expr(a, 0)).collect()
}
fn pairs(n: &Node) -> Vec<String> {
    n.args.chunks(2).map(|p| format!("{}: {}", expr(&p[0], 0), p.get(1).map_or("0".into(), |v| expr(v, 0)))).collect()
}

/// How tight a value holds together, like in syntax.rs: what is looser needs ( ).
fn level(n: &Node) -> u8 {
    match (n.kind.as_str(), n.text.as_str()) {
        ("pick", _) => 0,
        ("op", "or") => 1,
        ("op", "and") => 2,
        ("not", _) => 3,
        ("op", "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "not in") | ("chain", _) => 4,
        ("to", _) => 5,
        ("op", "+" | "-") => 6,
        ("op", "*" | "/" | "//" | "%") => 7,
        ("minus", _) | ("op", "**") => 8,
        ("number", t) if t.starts_with('-') => 8,
        _ => 10,
    }
}

fn expr(n: &Node, min: u8) -> String {
    let e = |i: usize, min: u8| n.args.get(i).map_or("0".into(), |a| expr(a, min));
    let l = level(n);
    let out = match n.kind.as_str() {
        "number" | "bool" | "name" => n.text.clone(),
        "self" => "self".into(),
        "text" | "part" => written(&[node("part", n.text.clone(), vec![])], n.long),
        "join" => written(&n.args, n.long),
        "list" => format!("[{}]", values(n, 0).join(", ")),
        "map" => format!("{{{}}}", pairs(n).join(", ")),
        "minus" => format!("-{}", e(0, 8)),
        "not" => format!("not {}", e(0, 3)),
        "chain" => {
            let more = n.names.iter().enumerate().map(|(i, s)| format!(" {s} {}", e(i + 1, 5)));
            e(0, 5) + &more.collect::<String>()
        }
        "op" => {
            let (a, b) = match l {
                4 => (5, 5),
                8 => (10, 8),
                _ => (l, l + 1),
            };
            format!("{} {} {}", e(0, a), n.text, e(1, b))
        }
        "to" => format!("{} to {}{}", e(0, 6), e(1, 6), if n.args.len() > 2 { format!(" step {}", e(2, 6)) } else { String::new() }),
        "call" => format!("{}({})", n.text, values(n, 0).join(", ")),
        "method" => format!("{}.{}({})", e(0, 10), n.text, values(n, 1).join(", ")),
        // without ( ), f(x) and p.hit(x) are other blocks
        "invoke" => format!("{}({})", e(0, if n.args.first().is_some_and(|f| matches!(f.kind.as_str(), "name" | "dot")) { 11 } else { 10 }), values(n, 1).join(", ")),
        "dot" => format!("{}.{}", e(0, 10), n.text),
        "at" => format!("{}[{}]", e(0, 10), e(1, 0)),
        "pick" => format!("{} if {} else {}", e(1, 1), e(0, 1), e(2, 0)),
        "each" => {
            let test = if n.args.len() > 2 { format!(" if {}", e(2, 1)) } else { String::new() };
            format!("[{} for {} in {}{test}]", e(0, 0), n.names.join(", "), e(1, 1))
        }
        "parallel" => format!("parallel {}", e(0, 10)),
        _ => n.text.clone(),
    };
    if l < min { format!("({out})") } else { out }
}

/// A text between quotes. The parts that are not letters are values, between { }.
fn written(parts: &[Node], long: bool) -> String {
    let letters = |n: &&Node| n.kind == "part";
    let has = |c: char| parts.iter().filter(letters).any(|n| n.text.contains(c));
    let quote = if !long && has('"') && !has('\'') { '\'' } else { '"' };
    let mut out = String::from(if long { "\"\"\"\n" } else if quote == '"' { "\"" } else { "'" });
    for n in parts {
        if !letters(&n) {
            out += &format!("{{{}}}", expr(n, 0));
            continue;
        }
        for c in n.text.chars() {
            match c {
                '\\' | '{' | '}' => out.extend(['\\', c]),
                c if c == quote => out.extend(['\\', c]),
                '\n' if long => out.push('\n'),
                '\t' if long => out.push('\t'),
                '\n' => out += "\\n",
                '\t' => out += "\\t",
                '\r' => out += "\\r",
                '\0' => out += "\\0",
                '\x1b' => out += "\\e",
                c => out.push(c),
            }
        }
    }
    out + if long { "\"\"\"" } else if quote == '"' { "\"" } else { "'" }
}

/// A piece of program that goes to another column. The lines of a long text stay where they are.
fn moved(src: &str, from: usize, to: usize) -> String {
    if from == to || !src.contains('\n') {
        return src.into();
    }
    let inside = |line: usize| {
        syntax::words(src).is_ok_and(|w| w.iter().any(|(t, a, b)| matches!(t, Tok::Str(_)) && *a < line && line < *b))
    };
    let mut at = 0;
    let mut out = vec![];
    for l in src.split('\n') {
        if at == 0 || inside(at) {
            out.push(l.to_string());
        } else {
            let body = l.trim_start();
            let col = l[..l.len() - body.len()].chars().fold(0, |w, c| if c == '\t' { (w / 4 + 1) * 4 } else { w + 1 });
            out.push(" ".repeat((col + to).saturating_sub(from)) + body);
        }
        at += l.chars().count() + 1;
    }
    out.join("\n")
}

// ------------------------------------------------------------------ JSON

/// {"tree": [...]}, or {"mistake": {...}}: for the page.
pub fn read_page(text: &str, say: &dyn Fn(&str) -> String) -> String {
    match read(text) {
        Ok(t) => format!("{{\"tree\":{t}}}"),
        Err(e) => mistake(&syntax::Files::default(), &e, say),
    }
}
/// {"mistake": {"line": 3, "message": "...", "hint": "...", "file": "..."}}. `say` translates.
pub fn mistake(files: &syntax::Files, e: &syntax::Error, say: &dyn Fn(&str) -> String) -> String {
    let mut out = format!("{{\"mistake\":{{\"line\":{},\"column\":{},\"message\":", e.line, e.col);
    quote(&say(&e.msg), &mut out);
    out += ",\"hint\":";
    quote(&say(e.hint.as_deref().unwrap_or("")), &mut out);
    out += ",\"file\":";
    quote(if e.file > 0 { &files.names[e.file as usize] } else { "" }, &mut out);
    out + "}}"
}

/// Writes a text between " ".
pub fn quote(t: &str, out: &mut String) {
    out.push('"');
    for c in t.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => *out += "\\n",
            c if c < ' ' => *out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Only what is not empty, except for the letters of a text.
fn show(n: &Node, out: &mut String) {
    *out += "{\"kind\":";
    quote(&n.kind, out);
    for (name, t) in [("text", &n.text), ("note", &n.note), ("src", &n.src)] {
        if !t.is_empty() || name == "text" && matches!(n.kind.as_str(), "text" | "part" | "note" | "catch") {
            *out += &format!(",\"{name}\":");
            quote(t, out);
        }
    }
    for (name, v) in [("args", &n.args), ("body", &n.body), ("next", &n.next)] {
        if !v.is_empty() {
            *out += &format!(",\"{name}\":[");
            for (i, x) in v.iter().enumerate() {
                *out += if i > 0 { "," } else { "" };
                show(x, out);
            }
            out.push(']');
        }
    }
    for (name, v) in [("names", &n.names), ("inner", &n.inner), ("over", &n.over)] {
        if !v.is_empty() {
            *out += &format!(",\"{name}\":[");
            for (i, x) in v.iter().enumerate() {
                *out += if i > 0 { "," } else { "" };
                quote(x, out);
            }
            out.push(']');
        }
    }
    for (name, v) in [("at", n.at), ("col", n.col)] {
        if v > 0 {
            *out += &format!(",\"{name}\":{v}");
        }
    }
    for (name, v) in [("gap", n.gap), ("one", n.one), ("long", n.long)] {
        if v {
            *out += &format!(",\"{name}\":true");
        }
    }
    out.push('}');
}

/// No column is further, or a wrong tree could fill the memory with spaces.
const FAR: u32 = 10_000;

struct Json<'a> {
    src: &'a [u8],
    i: usize,
    depth: u32,
}
type Bad<T> = Result<T, String>;

/// The JSON that the page sends: a list of nodes. What a node doesn't know is skipped.
pub fn parse(json: &str) -> Bad<Vec<Node>> {
    let mut j = Json { src: json.as_bytes(), i: 0, depth: 0 };
    let v = j.list(Json::node)?;
    if j.space() != 0 { j.bad() } else { Ok(v) }
}

impl Json<'_> {
    fn bad<T>(&self) -> Bad<T> {
        Err(format!("this tree of blocks is not right at letter {}", self.i))
    }
    fn space(&mut self) -> u8 {
        while matches!(self.src.get(self.i), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.i += 1;
        }
        self.src.get(self.i).copied().unwrap_or(0)
    }
    fn eat(&mut self, c: u8) -> Bad<()> {
        if self.space() != c {
            return self.bad();
        }
        self.i += 1;
        Ok(())
    }
    fn many(&mut self, open: u8, close: u8, mut each: impl FnMut(&mut Self) -> Bad<()>) -> Bad<()> {
        self.eat(open)?;
        self.depth += 1;
        if self.depth > 2000 {
            return self.bad();
        }
        if self.space() != close {
            loop {
                each(self)?;
                if self.space() != b',' {
                    break;
                }
                self.i += 1;
            }
        }
        self.depth -= 1;
        self.eat(close)
    }
    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Bad<T>) -> Bad<Vec<T>> {
        let mut out = vec![];
        self.many(b'[', b']', |j| {
            out.push(item(j)?);
            Ok(())
        })?;
        Ok(out)
    }
    fn node(&mut self) -> Bad<Node> {
        let mut n = Node::default();
        self.many(b'{', b'}', |j| {
            let name = j.text()?;
            j.eat(b':')?;
            match name.as_str() {
                "kind" => n.kind = j.text()?,
                "text" => n.text = j.text()?,
                "note" => n.note = j.text()?,
                "src" => n.src = j.text()?,
                "args" => n.args = j.list(Json::node)?,
                "body" => n.body = j.list(Json::node)?,
                "next" => n.next = j.list(Json::node)?,
                "names" => n.names = j.list(Json::text)?,
                "inner" => n.inner = j.list(Json::text)?,
                "over" => n.over = j.list(Json::text)?,
                "id" => n.id = j.number()?,
                "at" => n.at = j.number()?.min(FAR),
                "col" => n.col = j.number()?.min(FAR),
                "gap" => n.gap = j.yes()?,
                "one" => n.one = j.yes()?,
                "long" => n.long = j.yes()?,
                _ => return j.bad(),
            }
            Ok(())
        })?;
        Ok(n)
    }
    fn word(&mut self) -> &str {
        self.space();
        let from = self.i;
        while self.src.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric()) {
            self.i += 1;
        }
        std::str::from_utf8(&self.src[from..self.i]).unwrap_or("")
    }
    fn number(&mut self) -> Bad<u32> {
        self.word().parse().or_else(|_| self.bad())
    }
    fn yes(&mut self) -> Bad<bool> {
        self.word().parse().or_else(|_| self.bad())
    }
    fn text(&mut self) -> Bad<String> {
        self.eat(b'"')?;
        let mut out = vec![];
        loop {
            let c = *self.src.get(self.i).ok_or("this tree of blocks stops too early")?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).or_else(|_| self.bad()),
                b'\\' => {
                    let c = self.src.get(self.i).copied().unwrap_or(0);
                    self.i += 1;
                    let real = match c {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\x08',
                        b'f' => '\x0c',
                        b'u' => self.letter()?,
                        b'"' | b'\\' | b'/' => c as char,
                        _ => return self.bad(),
                    };
                    out.extend_from_slice(real.encode_utf8(&mut [0; 4]).as_bytes());
                }
                c => out.push(c),
            }
        }
    }
    fn letter(&mut self) -> Bad<char> {
        let four = |j: &mut Self| {
            let s = j.src.get(j.i..j.i + 4).and_then(|s| std::str::from_utf8(s).ok());
            j.i += 4;
            s.and_then(|s| u32::from_str_radix(s, 16).ok())
        };
        let Some(mut c) = four(self) else { return self.bad() };
        if (0xD800..0xDC00).contains(&c) && self.src.get(self.i..self.i + 2) == Some(b"\\u") {
            self.i += 2;
            let Some(low) = four(self) else { return self.bad() };
            c = 0x10000 + ((c - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF);
        }
        Ok(char::from_u32(c).unwrap_or('\u{FFFD}'))
    }
}
