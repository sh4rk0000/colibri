//! Text -> tokens -> syntax tree.

pub use crate::names::Module;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Error {
    pub file: u32,
    pub line: u32,
    pub col: u32,
    pub msg: String,
    pub hint: Option<String>,
}
pub type Res<T> = Result<T, Error>;

pub fn err<T>(at: Pos, msg: impl Into<String>) -> Res<T> {
    Err(Error { file: at.file, line: at.line, col: at.col, msg: msg.into(), hint: None })
}
pub fn err_hint<T>(at: Pos, msg: impl Into<String>, hint: impl Into<String>) -> Res<T> {
    Err(Error { file: at.file, line: at.line, col: at.col, msg: msg.into(), hint: Some(hint.into()) })
}

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
    pub file: u32,
}
/// Shows nothing: two programs are the same when only the places differ (see tidy.rs).
impl std::fmt::Debug for Pos {
    fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result {
        Ok(())
    }
}
impl Pos {
    /// Line and file in one number, for the messages of the compiled program.
    pub fn code(self) -> u32 {
        self.file.min(2000) << 20 | self.line.min((1 << 20) - 1)
    }
}

// ------------------------------------------------------------------ tree

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    IDiv,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub id: u32,
    pub at: Pos,
    pub kind: Kind,
}

#[derive(Debug, Clone)]
pub enum Kind {
    Int(i64),
    Dec(f64),
    Bool(bool),
    Text(String),
    Interp(Vec<Expr>),
    Name(String),
    SelfRef,
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    In(Box<Expr>, Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Range(Box<Expr>, Box<Expr>, Option<Box<Expr>>),
    Call(String, Args),
    Method(Box<Expr>, String, Args),
    /// actions["up"](x): the function is a value
    CallIt(Box<Expr>, Args),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    /// a if test else b: (test, a, b)
    Pick(Box<Expr>, Box<Expr>, Box<Expr>),
    /// [value for names in list if test]
    Each(Box<Expr>, Vec<(String, u32)>, Box<Expr>, Option<Box<Expr>>),
    /// parallel [value for names in list if test]: always an Each inside
    Parallel(Box<Expr>),
}

#[derive(Debug, Clone, Default)]
pub struct Args {
    pub list: Vec<Expr>,
    pub named: Vec<(String, Expr)>,
}

#[derive(Debug)]
pub struct Stmt {
    pub at: Pos,
    pub kind: Do,
}

#[derive(Debug)]
pub enum Do {
    Expr(Expr),
    Assign(Vec<Expr>, Vec<Expr>),
    Change(Expr, Op, Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    Repeat(Option<Expr>, Vec<Stmt>),
    For(Vec<(String, u32)>, Expr, Vec<Stmt>),
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    Global(Vec<String>),
    Try(Vec<Stmt>, Option<(String, u32)>, Vec<Stmt>),
    /// The value, the cases, and the `else`.
    Match(Expr, Vec<Case>, Option<Vec<Stmt>>),
}

/// The values of a `match` that have the same lines. A value can be `1 to 9`.
#[derive(Debug)]
pub struct Case {
    pub values: Vec<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub default: Option<Expr>,
}

#[derive(Debug)]
pub struct Func {
    pub name: String,
    pub at: Pos,
    pub params: Vec<Param>,
    pub body: Vec<Stmt>,
}

#[derive(Debug)]
pub struct Thing {
    pub name: String,
    pub at: Pos,
    pub fields: Vec<(String, Pos, Expr)>,
    pub methods: Vec<Rc<Func>>,
}

#[derive(Debug, Default)]
pub struct Program {
    pub funcs: Vec<Rc<Func>>,
    pub things: Vec<Rc<Thing>>,
    pub main: Vec<Stmt>,
    /// For each file: does it come with Colibri?
    pub included: Vec<bool>,
}

pub enum Node<'a> {
    Stmt(&'a Stmt),
    Expr(&'a Expr),
}
/// Visits every line and every value.
pub fn walk<'a>(b: &'a [Stmt], f: &mut dyn FnMut(Node<'a>)) {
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
            Do::Match(e, cases, other) => {
                walk_expr(e, f);
                for c in cases {
                    c.values.iter().for_each(|e| walk_expr(e, f));
                    walk(&c.body, f);
                }
                other.iter().for_each(|b| walk(b, f));
            }
            Do::Return(None) | Do::Pass | Do::Break | Do::Continue | Do::Global(_) => {}
        }
    }
}
pub fn walk_expr<'a>(e: &'a Expr, f: &mut dyn FnMut(Node<'a>)) {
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
        Kind::Method(o, _, a) | Kind::CallIt(o, a) => {
            walk_expr(o, f);
            a.list.iter().chain(a.named.iter().map(|x| &x.1)).for_each(|e| walk_expr(e, f));
        }
        Kind::Int(_) | Kind::Dec(_) | Kind::Bool(_) | Kind::Text(_) | Kind::Name(_) | Kind::SelfRef => {}
    }
}

// ------------------------------------------------------------------ tokens

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64),
    Dec(f64),
    Str(Vec<Part>),
    Name(String),
    Sym(&'static str),
    Line,
    Indent,
    Dedent,
    End,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(String),
    Code(Vec<(Tok, Pos)>),
}

const SYMBOLS: &[&str] = &[
    "**=", "//=", "**", "//", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "+", "-", "*", "/", "%", "<", ">", "=", "(", ")",
    "[", "]", "{", "}", ",", ".", ":",
];

struct Lexer {
    src: Vec<char>,
    i: usize,
    at: Pos,
    depth: u32,
}

impl Lexer {
    fn peek(&self, n: usize) -> char {
        self.src.get(self.i + n).copied().unwrap_or('\0')
    }
    fn next(&mut self) -> char {
        let c = self.peek(0);
        self.i += 1;
        if c == '\n' {
            self.at = Pos { line: self.at.line + 1, col: 1, file: self.at.file };
        } else {
            self.at.col += 1;
        }
        c
    }

    /// Reads the whole file, or up to the closing `}` when inside "a {text}".
    fn tokens(&mut self, in_text: bool) -> Res<Vec<(Tok, Pos)>> {
        let mut out: Vec<(Tok, Pos)> = vec![];
        let mut indents = vec![0u32];
        let mut brackets: Vec<(char, Pos)> = vec![];
        let mut line_start = !in_text;
        loop {
            if line_start && brackets.is_empty() {
                line_start = false;
                let mut width = 0;
                loop {
                    match self.peek(0) {
                        ' ' => width += 1,
                        '\t' => width = (width / 4 + 1) * 4,
                        '\r' => {}
                        _ => break,
                    }
                    self.next();
                }
                match self.peek(0) {
                    '\n' => {
                        self.next();
                        line_start = true;
                        continue;
                    }
                    '#' => {}
                    '\0' if self.i >= self.src.len() => {}
                    _ => {
                        if width > *indents.last().unwrap() {
                            indents.push(width);
                            out.push((Tok::Indent, self.at));
                        }
                        while width < *indents.last().unwrap() {
                            indents.pop();
                            out.push((Tok::Dedent, self.at));
                        }
                        if width != *indents.last().unwrap() {
                            return err_hint(self.at, "this line is not lined up with the lines above", "use 4 spaces for each level");
                        }
                    }
                }
            }
            let at = self.at;
            let c = self.peek(0);
            if self.i >= self.src.len() {
                if in_text {
                    return err_hint(at, "a `{` in this text is never closed", "write \\{ if you want a real {");
                }
                if let Some((b, p)) = brackets.last() {
                    return err(*p, format!("this `{b}` is never closed"));
                }
                if !matches!(out.last(), None | Some((Tok::Line, _))) {
                    out.push((Tok::Line, at));
                }
                for _ in 1..indents.len() {
                    out.push((Tok::Dedent, at));
                }
                out.push((Tok::End, at));
                return Ok(out);
            }
            match c {
                '\n' => {
                    if in_text {
                        return err_hint(at, "a `{` in this text is never closed", "write \\{ if you want a real {");
                    }
                    self.next();
                    if brackets.is_empty() {
                        if !matches!(out.last(), None | Some((Tok::Line, _))) {
                            out.push((Tok::Line, at));
                        }
                        line_start = true;
                    }
                }
                ' ' | '\t' | '\r' => {
                    self.next();
                }
                '#' => {
                    while self.i < self.src.len() && self.peek(0) != '\n' {
                        self.next();
                    }
                }
                '"' | '\'' => {
                    let t = self.text(c)?;
                    out.push((t, at));
                }
                '0'..='9' => {
                    let t = self.number()?;
                    out.push((t, at));
                }
                _ if c.is_alphabetic() || c == '_' => {
                    let mut s = String::new();
                    while self.peek(0).is_alphanumeric() || self.peek(0) == '_' {
                        s.push(self.next());
                    }
                    out.push((Tok::Name(s), at));
                }
                '=' if self.peek(1) == '>' => {
                    return err_hint(at, "`=>` doesn't exist here", "to compare, write >=. To make a function, use `func`")
                }
                _ => {
                    let Some(sym) = SYMBOLS.iter().find(|s| s.chars().enumerate().all(|(k, ch)| self.peek(k) == ch)) else {
                        return match c {
                            '&' => err_hint(at, "`&` doesn't exist here", "write `and`"),
                            '|' => err_hint(at, "`|` doesn't exist here", "write `or`"),
                            '!' => err_hint(at, "`!` doesn't exist here", "write `not`"),
                            ';' => err_hint(at, "`;` is not needed", "just start a new line"),
                            '“' | '”' | '«' | '»' | '‘' | '’' => err_hint(at, "these quotes don't work", "use the simple ones: \"text\""),
                            _ => err(at, format!("I don't understand the character `{c}`")),
                        };
                    };
                    match *sym {
                        "(" | "[" | "{" => brackets.push((c, at)),
                        ")" | "]" | "}" => match brackets.pop() {
                            None if in_text && c == '}' => {
                                self.next();
                                out.push((Tok::End, at));
                                return Ok(out);
                            }
                            Some((b, _)) if matches!((b, c), ('(', ')') | ('[', ']') | ('{', '}')) => {}
                            Some((b, _)) => return err(at, format!("this `{c}` doesn't match the `{b}` opened before")),
                            None => return err(at, format!("this `{c}` closes nothing")),
                        },
                        _ => {}
                    }
                    for _ in 0..sym.len() {
                        self.next();
                    }
                    out.push((Tok::Sym(sym), at));
                }
            }
        }
    }

    fn number(&mut self) -> Res<Tok> {
        let at = self.at;
        let mut s = String::new();
        let mut dec = false;
        loop {
            let c = self.peek(0);
            if c.is_ascii_digit() {
                s.push(c);
            } else if c == '.' && !dec && self.peek(1).is_ascii_digit() {
                dec = true;
                s.push('.');
            } else if (c == 'e' || c == 'E')
                && !s.contains('e')
                && (self.peek(1).is_ascii_digit() || (matches!(self.peek(1), '-' | '+') && self.peek(2).is_ascii_digit()))
            {
                dec = true;
                s.push('e');
                self.next();
                s.push(self.peek(0));
            } else if c != '_' {
                break;
            }
            self.next();
        }
        if self.peek(0).is_alphabetic() {
            return err_hint(at, "a name can't start with a number", "put the letters first, like `x2`");
        }
        if dec {
            let v: f64 = s.parse().unwrap_or(f64::INFINITY);
            return if v.is_finite() { Ok(Tok::Dec(v)) } else { err(at, "this number is too big") };
        }
        match s.parse() {
            Ok(v) => Ok(Tok::Int(v)),
            Err(_) => err_hint(at, "this whole number is too big", "add .0 at the end to make it a decimal number"),
        }
    }

    fn text(&mut self, quote: char) -> Res<Tok> {
        let start = self.at;
        if self.depth > 20 {
            return err(start, "too many texts inside texts");
        }
        self.next();
        // """ long text on several lines """
        let long = self.peek(0) == quote && self.peek(1) == quote;
        if long {
            self.next();
            self.next();
            if self.peek(0) == '\r' {
                self.next();
            }
            if self.peek(0) == '\n' {
                self.next();
            }
        }
        let mut parts = vec![];
        let mut s = String::new();
        loop {
            let at = self.at;
            if self.i >= self.src.len() || (!long && self.peek(0) == '\n') {
                return err_hint(start, "this text is never closed", format!("add {quote} at the end"));
            }
            let c = self.next();
            match c {
                _ if c == quote && !long => break,
                _ if c == quote && self.peek(0) == quote && self.peek(1) == quote => {
                    self.next();
                    self.next();
                    break;
                }
                '\\' => match self.next() {
                    'n' => s.push('\n'),
                    't' => s.push('\t'),
                    'r' => s.push('\r'),
                    '0' => s.push('\0'),
                    'e' => s.push('\x1b'),
                    c @ ('\\' | '"' | '\'' | '{' | '}') => s.push(c),
                    c => return err_hint(at, format!("`\\{c}` means nothing"), "write \\\\ for a real \\"),
                },
                '{' => {
                    if !s.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut s)));
                    }
                    self.depth += 1;
                    let code = self.tokens(true)?;
                    self.depth -= 1;
                    if code.len() == 1 {
                        return err_hint(at, "there is nothing between { and }", "write \\{\\} if you want real braces");
                    }
                    parts.push(Part::Code(code));
                }
                '\r' if self.peek(0) == '\n' => {}
                _ => s.push(c),
            }
        }
        if !s.is_empty() || parts.is_empty() {
            parts.push(Part::Text(s));
        }
        Ok(Tok::Str(parts))
    }
}

/// Every word of a text, with the place of its first letter and the place just after it.
pub fn words(text: &str) -> Res<Vec<(Tok, usize, usize)>> {
    let mut l = Lexer { src: text.chars().collect(), i: 0, at: Pos { line: 1, col: 1, file: 0 }, depth: 0 };
    let toks = l.tokens(false)?;
    let mut lines = vec![0];
    lines.extend(l.src.iter().enumerate().filter(|(_, c)| **c == '\n').map(|(i, _)| i + 1));
    let mut out = vec![];
    for (t, at) in toks {
        let from = lines[at.line as usize - 1] + at.col as usize - 1;
        let to = match &t {
            Tok::Sym(s) => from + s.len(),
            Tok::Name(n) => from + n.chars().count(),
            Tok::Line | Tok::Indent | Tok::Dedent | Tok::End => from,
            Tok::Int(_) | Tok::Dec(_) | Tok::Str(_) => {
                l.i = from;
                if let Tok::Str(_) = t { l.text(l.src[from])? } else { l.number()? };
                l.i
            }
        };
        out.push((t, from, to));
    }
    Ok(out)
}

// ------------------------------------------------------------------ parser

struct Parser {
    toks: Vec<(Tok, Pos)>,
    i: usize,
    ids: u32,
    depth: u32,
    /// How many `elif` we are in: each one is inside the one before it, and C has a limit.
    chain: u32,
    /// This file has a function called `match`, or `pass`.
    own_match: bool,
    own_pass: bool,
}

pub const KEYWORDS: &[&str] = &[
    "if", "else", "elif", "while", "repeat", "for", "in", "func", "thing", "return", "break", "continue", "and", "or", "not", "true",
    "false", "global", "self", "try", "catch",
];

/// Is this `match` the word of the language? It can also be a name of the program, like in
/// `match = 3` or `match(x)`. `after` is what follows it, `mine` that there is a `func match`.
pub fn is_match<'a>(mut after: impl Iterator<Item = &'a Tok>, mine: bool) -> bool {
    let first = after.next();
    let mut deeper = || after.find(|t| **t == Tok::Line).is_some() && after.next() == Some(&Tok::Indent);
    match first {
        Some(Tok::Name(n)) if KEYWORDS.contains(&n.as_str()) && !["true", "false", "self", "not"].contains(&n.as_str()) => false,
        Some(Tok::Name(_) | Tok::Str(_) | Tok::Int(_) | Tok::Dec(_)) => !mine || deeper(),
        Some(Tok::Sym("(" | "[" | "{" | "-")) => !mine && deeper(),
        Some(Tok::Line) => after.next() == Some(&Tok::Indent),
        _ => false,
    }
}
/// A word that starts a value, not one that goes on, like in `x to 5`.
fn starts(t: &Tok) -> bool {
    matches!(t, Tok::Name(n) if n != "to" && n != "step" && !KEYWORDS.contains(&n.as_str()))
}
pub fn has_func<'a>(mut toks: impl Iterator<Item = &'a Tok>, name: &str) -> bool {
    let is = |t: &Tok, name: &str| matches!(t, Tok::Name(n) if n == name);
    let mut func = false;
    toks.any(|t| std::mem::replace(&mut func, is(t, "func")) && is(t, name))
}

/// The files of a program. The first one is the one given to `coli`.
#[derive(Default)]
pub struct Files {
    pub names: Vec<String>,
    pub texts: Vec<String>,
    pub paths: Vec<PathBuf>,
    pub module_of: Vec<usize>,
    pub modules: Vec<Module>,
    pub included: Vec<bool>,
    /// Files that are in memory, for the web page and for editors.
    pub ready: Vec<(PathBuf, String)>,
    /// Only the first file, not those that it imports.
    alone: bool,
}

/// The tree of one text, for `coli tidy`: what it imports may be missing.
pub fn parse_alone(files: &mut Files, path: &Path, text: &str) -> Res<Program> {
    let mut prog = Program::default();
    files.alone = true;
    files.ready.push((path.to_path_buf(), text.to_string()));
    parse_file(files, path, &mut prog, &mut 0, Pos::default(), 0)?;
    Ok(prog)
}

pub fn parse(files: &mut Files, path: &Path) -> Res<Program> {
    let mut prog = Program::default();
    let mut ids = 0;
    files.modules.push(Module::default());
    parse_file(files, path, &mut prog, &mut ids, Pos::default(), 0)?;
    crate::names::separate(files, &mut prog)?;
    prog.included = files.included.clone();
    if let Some(t) = prog.things.iter().find(|t| prog.funcs.iter().any(|f| f.name == t.name)) {
        return err(t.at, format!("`{}` is both a thing and a function: rename one", t.name));
    }
    Ok(prog)
}

/// The file of `import name`: next to this file, or in the folder `packages` here or higher.
fn find_import(files: &Files, from: &Path, name: &str) -> Option<PathBuf> {
    let here = from.parent().unwrap_or(Path::new("")).join(format!("{name}.coli"));
    let itself = here.canonicalize().is_ok_and(|h| from.canonicalize().is_ok_and(|f| f == h)); // json.coli can import json
    if let Some(m) = crate::included::find(Path::new(name)) {
        return Some(PathBuf::from(m.name)); // even next to a game.coli: that one is import "./game"
    }
    if here.is_file() && !itself {
        return Some(here);
    }
    let package = Path::new("packages").join(name).join(name).with_extension("coli");
    if files.ready.iter().any(|f| f.0 == package) {
        return Some(package);
    }
    find_package(from, name).or(itself.then_some(here))
}
fn find_package(from: &Path, name: &str) -> Option<PathBuf> {
    let base = Path::new(name).file_name()?;
    let inside = Path::new("packages").join(name).join(base).with_extension("coli");
    let full = from.canonicalize().ok()?;
    let found = full.ancestors().skip(1).map(|d| d.join(&inside)).find(|p| p.is_file())?;
    let cwd = std::env::current_dir().and_then(|d| d.canonicalize());
    Some(cwd.ok().and_then(|d| found.strip_prefix(d).ok().map(|p| p.to_path_buf())).unwrap_or(found))
}

fn parse_file(files: &mut Files, path: &Path, prog: &mut Program, ids: &mut u32, from: Pos, module: usize) -> Res<()> {
    let ready = crate::included::find(path); // web, json... are inside the compiler
    let real = if ready.is_some() { path.to_path_buf() } else { path.canonicalize().unwrap_or(path.to_path_buf()) };
    if let Some(i) = files.paths.iter().position(|p| *p == real) {
        if files.module_of[i] != module {
            return err_hint(from, "this file is already there with `import`", "choose: `import` or `use`, not both");
        }
        return Ok(()); // already there
    }
    let name = path.display().to_string();
    let memory = files.ready.iter().find(|f| f.0 == path || f.0 == real).map(|f| f.1.clone());
    let text = ready.map(|m| m.text.to_string()).or(memory);
    let bytes = match text.map_or_else(|| std::fs::read(path), |t| Ok(t.into())) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return err(from, format!("the file {name} doesn't exist")),
        Err(e) => return err(from, format!("can't read {name} ({e})")),
    };
    let Ok(src) = String::from_utf8(bytes) else { return err(from, format!("{name} is not a text file (save it as UTF-8)")) };
    let src = src.strip_prefix('\u{feff}').unwrap_or(&src).to_string();
    let file = files.names.len() as u32;
    files.names.push(name);
    files.texts.push(src.clone());
    files.paths.push(real);
    files.module_of.push(module);
    files.included.push(ready.is_some());
    let toks = Lexer { src: src.chars().collect(), i: 0, at: Pos { line: 1, col: 1, file }, depth: 0 }.tokens(false)?;
    let own = |name| has_func(toks.iter().map(|t| &t.0), name);
    let (own_match, own_pass) = (own("match"), own("pass"));
    let mut p = Parser { toks, i: 0, ids: *ids, depth: 0, chain: 0, own_match, own_pass };
    while *p.peek() != Tok::End {
        if p.is_word("func") {
            let f = p.func()?;
            if prog.funcs.iter().any(|g| g.name == f.name && files.module_of[g.at.file as usize] == module) {
                return err(f.at, format!("the function `{}` already exists", f.name));
            }
            prog.funcs.push(Rc::new(f));
        } else if p.is_word("thing") {
            let t = p.thing()?;
            if prog.things.iter().any(|g| g.name == t.name && files.module_of[g.at.file as usize] == module) {
                return err(t.at, format!("the thing `{}` already exists", t.name));
            }
            prog.things.push(Rc::new(t));
        } else if p.is_word("use") && matches!(p.toks[p.i + 1].0, Tok::Str(_)) {
            p.next();
            let at = p.at();
            let Tok::Str(parts) = p.next() else { unreachable!() };
            let [Part::Text(name)] = parts.as_slice() else { return err(at, "`use` needs a simple name, like use \"tools\"") };
            p.end_line()?;
            if files.alone {
                continue;
            }
            let mut other = path.parent().unwrap_or(Path::new("")).join(name);
            if other.extension().is_none() {
                other.set_extension("coli");
            }
            *ids = p.ids;
            parse_file(files, &other, prog, ids, at, module)?;
            p.ids = *ids;
        } else if p.is_word("import") && matches!(p.toks[p.i + 1].0, Tok::Str(_) | Tok::Name(_)) {
            p.next();
            let at = p.at();
            let name = match p.next() {
                Tok::Name(n) => n,
                Tok::Str(parts) => match parts.as_slice() {
                    [Part::Text(n)] => n.strip_suffix(".coli").unwrap_or(n).to_string(),
                    _ => return err(at, "`import` needs a simple name, like import tools"),
                },
                _ => unreachable!(),
            };
            if p.is(",") {
                return err_hint(p.at(), "import one thing per line", format!("import {name}"));
            }
            if p.is(".") {
                return err_hint(p.at(), "I didn't expect `.` here", format!("for a file in a folder: import \"{name}/file\""));
            }
            let short = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
            let nat = p.at();
            let alias = if p.eat_word("as") { p.name("a name")? } else { short.clone() };
            p.end_line()?;
            let fine = alias.chars().all(|c| c.is_alphanumeric() || c == '_') && !alias.starts_with(|c: char| c.is_ascii_digit());
            if alias.is_empty() || !fine || KEYWORDS.contains(&alias.as_str()) {
                return err_hint(at, format!("`{alias}` can't be a name in a program"), format!("give it one: import \"{name}\" as tools"));
            }
            if files.alone {
                continue;
            }
            let Some(other) = find_import(files, path, &name) else {
                if crate::names::INCLUDED.contains(&name.as_str()) {
                    return err_hint(at, format!("no need to import `{name}`"), "files, random, time and maths are already included: remove this line");
                }
                return err_hint(at, format!("I can't find `{name}`"), format!("make a file {name}.coli, or get the package: coli add {name}"));
            };
            let real = other.canonicalize().unwrap_or(other.clone());
            let to = match files.paths.iter().position(|p| *p == real) {
                Some(i) => files.module_of[i],
                None => {
                    let taken = files.modules.iter().filter(|m| m.name.split('~').next() == Some(&short)).count();
                    let name = if taken == 0 { short } else { format!("{short}~{}", taken + 1) };
                    let ready = crate::included::find(&other).is_some();
                    let mine = path.parent().unwrap_or(Path::new("")).join(format!("{name}.coli"));
                    files.modules.push(Module { name, included: ready, hides: ready && mine.is_file(), ..Default::default() });
                    let to = files.modules.len() - 1;
                    *ids = p.ids;
                    parse_file(files, &other, prog, ids, at, to)?;
                    p.ids = *ids;
                    to
                }
            };
            if to == module {
                return err(at, "a file can't import itself");
            }
            if files.modules[module].imports.insert(alias.clone(), (to, at)).is_some_and(|old| old.0 != to) {
                return err_hint(nat, format!("there are two `{alias}`"), format!("give one another name: import {name} as other"));
            }
        } else {
            p.stmt(&mut prog.main)?;
        }
    }
    *ids = p.ids;
    Ok(())
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].0
    }
    fn at(&self) -> Pos {
        self.toks[self.i].1
    }
    fn next(&mut self) -> Tok {
        let t = self.toks[self.i].0.clone();
        if self.i + 1 < self.toks.len() {
            self.i += 1;
        }
        t
    }
    fn is(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Sym(x) if *x == s)
    }
    fn is_word(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Name(x) if x == s)
    }
    fn eat(&mut self, s: &str) -> bool {
        let yes = self.is(s);
        if yes {
            self.next();
        }
        yes
    }
    fn eat_word(&mut self, s: &str) -> bool {
        let yes = self.is_word(s);
        if yes {
            self.next();
        }
        yes
    }
    fn found(&self) -> String {
        match self.peek() {
            Tok::Int(v) => format!("`{v}`"),
            Tok::Dec(v) => format!("`{v}`"),
            Tok::Str(_) => "a text".into(),
            Tok::Name(n) => format!("`{n}`"),
            Tok::Sym(s) => format!("`{s}`"),
            Tok::Line | Tok::Dedent | Tok::End => "the end of the line".into(),
            Tok::Indent => "extra spaces".into(),
        }
    }
    fn expect(&mut self, s: &str) -> Res<()> {
        if self.eat(s) {
            return Ok(());
        }
        err(self.at(), format!("I expected `{s}` here, but found {}", self.found()))
    }
    fn name(&mut self, what: &str) -> Res<String> {
        let at = self.at();
        match self.peek().clone() {
            Tok::Name(n) if KEYWORDS.contains(&n.as_str()) => {
                err_hint(at, format!("`{n}` is a word of the language, it can't be {what}"), "choose another name")
            }
            Tok::Name(n) => {
                self.next();
                Ok(n)
            }
            _ => err(at, format!("I expected {what} here, but found {}", self.found())),
        }
    }
    fn mk(&mut self, at: Pos, kind: Kind) -> Expr {
        self.ids += 1;
        Expr { id: self.ids, at, kind }
    }
    fn end_line(&mut self) -> Res<()> {
        match self.peek() {
            Tok::Line => {
                self.next();
                Ok(())
            }
            Tok::End | Tok::Dedent => Ok(()),
            Tok::Sym("=") => err_hint(self.at(), "I didn't expect `=` here", "to compare two values, use =="),
            _ => err(self.at(), format!("I didn't expect {} here", self.found())),
        }
    }

    fn block(&mut self, what: &str) -> Res<Vec<Stmt>> {
        let colon = self.eat(":");
        let mut out = vec![];
        if *self.peek() != Tok::Line {
            if colon {
                self.stmt(&mut out)?; // if x > 3: print("yes")
                return Ok(out);
            }
            if self.is("=") {
                return err_hint(self.at(), "`=` gives a value to a name", "to compare two values, use ==");
            }
            return err(self.at(), format!("I didn't expect {} here", self.found()));
        }
        let at = self.at();
        self.next();
        if *self.peek() != Tok::Indent {
            return err_hint(at, format!("{what} needs something inside"), "put the lines below it 4 spaces to the right, or `pass` when there is nothing to do");
        }
        self.next();
        while !matches!(self.peek(), Tok::Dedent | Tok::End) {
            self.stmt(&mut out)?;
        }
        if *self.peek() == Tok::Dedent {
            self.next();
        }
        Ok(out)
    }

    fn func(&mut self) -> Res<Func> {
        self.next();
        let at = self.at();
        let name = self.name("the name of the function")?;
        if !self.is("(") {
            return err_hint(self.at(), "a function needs ( ) after its name", format!("func {name}()"));
        }
        self.next();
        let mut params: Vec<Param> = vec![];
        while !self.is(")") {
            let pat = self.at();
            let pname = self.name("a name")?;
            if params.iter().any(|p| p.name == pname) {
                return err(pat, format!("`{pname}` is there twice"));
            }
            let mut default = None;
            if self.eat("=") {
                let e = self.expr()?;
                let simple = match &e.kind {
                    Kind::List(v) => v.is_empty(),
                    Kind::Map(v) => v.is_empty(),
                    Kind::Neg(x) => matches!(x.kind, Kind::Int(_) | Kind::Dec(_)),
                    k => matches!(k, Kind::Int(_) | Kind::Dec(_) | Kind::Text(_) | Kind::Bool(_)),
                };
                if !simple {
                    return err(e.at, "a default value must be a simple number, text, true, false, [] or {}");
                }
                default = Some(e);
            } else if params.iter().any(|p| p.default.is_some()) {
                return err(pat, format!("`{pname}` needs a default value too, because the one before has one"));
            }
            params.push(Param { name: pname, default });
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        let body = self.block("a function")?;
        Ok(Func { name, at, params, body })
    }

    fn thing(&mut self) -> Res<Thing> {
        self.next();
        let at = self.at();
        let name = self.name("the name of the thing")?;
        let mut t = Thing { name, at, fields: vec![], methods: vec![] };
        self.eat(":");
        if *self.peek() != Tok::Line {
            return err(self.at(), format!("I didn't expect {} here", self.found()));
        }
        self.next();
        if *self.peek() != Tok::Indent {
            return err_hint(at, "a thing needs something inside", "for example:  life = 100");
        }
        self.next();
        while !matches!(self.peek(), Tok::Dedent | Tok::End) {
            let fat = self.at();
            if self.is_word("func") {
                let f = self.func()?;
                if t.fields.iter().any(|x| x.0 == f.name) || t.methods.iter().any(|m| m.name == f.name) {
                    return err(f.at, format!("`{}` is there twice in this thing", f.name));
                }
                t.methods.push(Rc::new(f));
                continue;
            }
            let fname = self.name("a name like `life = 100`, or a func")?;
            if t.fields.iter().any(|x| x.0 == fname) || t.methods.iter().any(|m| m.name == fname) {
                return err(fat, format!("`{fname}` is there twice in this thing"));
            }
            if !self.eat("=") {
                return err_hint(self.at(), format!("`{fname}` needs a starting value"), format!("{fname} = 0"));
            }
            let e = self.expr()?;
            self.end_line()?;
            t.fields.push((fname, fat, e));
        }
        if *self.peek() == Tok::Dedent {
            self.next();
        }
        Ok(t)
    }

    fn stmt(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        self.depth += 1;
        if self.depth > 200 {
            return err(self.at(), "too many blocks inside blocks");
        }
        let r = self.stmt_inner(out);
        self.depth -= 1;
        r
    }

    fn stmt_inner(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let at = self.at();
        let word = match self.peek() {
            Tok::Indent => return err_hint(at, "this line starts too far to the right", "line it up with the line above"),
            Tok::Name(n) => n.clone(),
            _ => String::new(),
        };
        let after = self.toks.get(self.i + 1).map(|t| t.0.clone()).unwrap_or(Tok::End);
        let kind = match word.as_str() {
            "if" => {
                self.next();
                self.if_rest()?
            }
            "while" => {
                self.next();
                let c = self.expr()?;
                Do::While(c, self.block("`while`")?)
            }
            "repeat" => {
                self.next();
                let n = if matches!(self.peek(), Tok::Line | Tok::Sym(":")) { None } else { Some(self.expr()?) };
                Do::Repeat(n, self.block("`repeat`")?)
            }
            "for" => {
                self.next();
                let mut names = vec![];
                loop {
                    let n = self.name("a name")?;
                    self.ids += 1;
                    names.push((n, self.ids));
                    if !self.eat(",") {
                        break;
                    }
                }
                if names.len() > 2 {
                    return err(at, "`for` can have one or two names, not more");
                }
                if !self.eat_word("in") {
                    return err_hint(self.at(), format!("I expected `in` here, but found {}", self.found()), "for i in 1 to 10");
                }
                let e = self.expr()?;
                Do::For(names, e, self.block("`for`")?)
            }
            "return" => {
                self.next();
                let v = if matches!(self.peek(), Tok::Line | Tok::End | Tok::Dedent) { None } else { Some(self.expr()?) };
                self.end_line()?;
                Do::Return(v)
            }
            "break" | "continue" => {
                self.next();
                self.end_line()?;
                if word == "break" {
                    Do::Break
                } else {
                    Do::Continue
                }
            }
            "pass" if after == Tok::Line && !self.own_pass => {
                self.next();
                self.end_line()?;
                Do::Pass
            }
            "global" => {
                self.next();
                let mut names = vec![self.name("a name")?];
                while self.eat(",") {
                    names.push(self.name("a name")?);
                }
                self.end_line()?;
                Do::Global(names)
            }
            "try" => {
                self.next();
                let body = self.block("`try`")?;
                if !self.eat_word("catch") {
                    return err_hint(self.at(), "a `try` needs a `catch` after it", "catch error");
                }
                let name = if matches!(self.peek(), Tok::Line | Tok::Sym(":")) {
                    None
                } else {
                    let n = self.name("a name")?;
                    self.ids += 1;
                    Some((n, self.ids))
                };
                Do::Try(body, name, self.block("`catch`")?)
            }
            "catch" => return err_hint(at, "this `catch` has no `try` before it", "line it up with its `try`"),
            "except" if matches!(after, Tok::Name(_) | Tok::Sym(":") | Tok::Line) => {
                return err_hint(at, "`except` doesn't exist here", "use `catch`")
            }
            "raise" | "throw" if matches!(after, Tok::Name(_) | Tok::Str(_)) => {
                return err_hint(at, format!("`{word}` doesn't exist here"), "use fail(\"what went wrong\")")
            }
            "use" if matches!(after, Tok::Str(_)) => return err_hint(at, "`use` can't be inside a block", "move it to the left edge"),
            "else" | "elif" => return err_hint(at, format!("this `{word}` has no `if` before it"), "line it up with its `if`"),
            "func" | "thing" => return err_hint(at, format!("a {word} can't be inside another block"), "move it to the left edge"),
            "def" | "fn" | "function" if matches!(after, Tok::Name(_)) => {
                return err_hint(at, format!("`{word}` doesn't exist here"), "use `func` to make a function")
            }
            "match" if is_match(self.after(), self.own_match) => {
                self.next();
                self.match_rest()?
            }
            "switch" if is_match(self.after(), false) => return err_hint(at, "`switch` doesn't exist here", "use `match`"),
            "class" | "struct" if matches!(after, Tok::Name(_)) => {
                return err_hint(at, format!("`{word}` doesn't exist here"), "use `thing`")
            }
            "import" if matches!(after, Tok::Name(_) | Tok::Str(_)) => {
                return err_hint(at, "`import` can't be inside a block", "move it to the left edge")
            }
            "from" | "using" | "include" | "require" if matches!(&after, Tok::Name(n) if !KEYWORDS.contains(&n.as_str())) => {
                return err_hint(at, format!("`{word}` doesn't exist here"), "write `import tools`, then tools.name(...)")
            }
            "let" | "var" | "const" if matches!(after, Tok::Name(_)) => {
                return err_hint(at, format!("`{word}` is not needed"), "just write `name = value`")
            }
            _ => {
                let mut left = vec![self.expr()?];
                while self.eat(",") {
                    left.push(self.expr()?);
                }
                if self.eat("=") {
                    let mut right = vec![self.expr()?];
                    while self.eat(",") {
                        right.push(self.expr()?);
                    }
                    if left.len() != right.len() {
                        return err(at, format!("{} names on the left, but {} values on the right", left.len(), right.len()));
                    }
                    for l in &left {
                        self.check_target(l)?;
                    }
                    self.end_line()?;
                    Do::Assign(left, right)
                } else {
                    if left.len() > 1 {
                        return err(self.at(), format!("I expected `=` here, but found {}", self.found()));
                    }
                    let e = left.pop().unwrap();
                    let op = match self.peek() {
                        Tok::Sym("+=") => Some(Op::Add),
                        Tok::Sym("-=") => Some(Op::Sub),
                        Tok::Sym("*=") => Some(Op::Mul),
                        Tok::Sym("/=") => Some(Op::Div),
                        Tok::Sym("//=") => Some(Op::IDiv),
                        Tok::Sym("%=") => Some(Op::Mod),
                        Tok::Sym("**=") => Some(Op::Pow),
                        _ => None,
                    };
                    if let Some(op) = op {
                        self.check_target(&e)?;
                        self.next();
                        let v = self.expr()?;
                        self.end_line()?;
                        Do::Change(e, op, v)
                    } else {
                        if let (Kind::Name(n), Tok::Str(_) | Tok::Int(_) | Tok::Name(_)) = (&e.kind, self.peek()) {
                            return err_hint(
                                self.at(),
                                format!("I didn't expect {} here", self.found()),
                                format!("to use a function, add ( ): {n}(...)"),
                            );
                        }
                        self.end_line()?;
                        match &e.kind {
                            Kind::Call(..) | Kind::Method(..) | Kind::CallIt(..) => Do::Expr(e),
                            Kind::Bin(Op::Eq, ..) => return err_hint(at, "this line does nothing", "to give a value, use a single ="),
                            Kind::Name(n) => return err_hint(at, "this line does nothing", format!("to use a function, add ( ): {n}()")),
                            _ => return err_hint(at, "this line does nothing", "use print(...) to show a value"),
                        }
                    }
                }
            }
        };
        out.push(Stmt { at, kind });
        Ok(())
    }

    fn after(&self) -> impl Iterator<Item = &Tok> {
        self.toks[self.i + 1..].iter().map(|t| &t.0)
    }
    fn match_rest(&mut self) -> Res<Do> {
        let what = self.expr()?;
        self.eat(":");
        let at = self.at();
        if *self.peek() != Tok::Line {
            return err(at, format!("I didn't expect {} here", self.found()));
        }
        self.next();
        if *self.peek() != Tok::Indent {
            return err_hint(at, "`match` needs something inside", "put the lines below it 4 spaces to the right, or `pass` when there is nothing to do");
        }
        self.next();
        let (mut cases, mut other) = (vec![], None);
        while !matches!(self.peek(), Tok::Dedent | Tok::End) {
            if other.is_some() {
                return err_hint(self.at(), "nothing can come after the `else` of a `match`", "put the `else` at the end");
            }
            if self.eat_word("else") {
                if self.is_word("if") {
                    return err_hint(self.at(), "there is no `else if` in a `match`", "put an `if` inside the `else`");
                }
                other = Some(self.block("`else`")?);
            } else {
                cases.push(self.case()?);
            }
        }
        if *self.peek() == Tok::Dedent {
            self.next();
        }
        if cases.is_empty() {
            return err_hint(at, "this `match` compares with nothing", "put a value above the `else`");
        }
        if self.is_word("else") {
            return err_hint(self.at(), "this `else` is not inside the `match`", "move it 4 spaces to the right, with the values");
        }
        Ok(Do::Match(what, cases, other))
    }
    fn case(&mut self) -> Res<Case> {
        let at = self.at();
        match (self.peek(), self.after().next()) {
            (Tok::Name(n), Some(t)) if n == "case" && (starts(t) || matches!(t, Tok::Str(_) | Tok::Int(_) | Tok::Dec(_))) => {
                return err_hint(at, "`case` is not needed here", "just write the value")
            }
            (Tok::Name(n), _) if n == "_" => return err_hint(at, "`_` doesn't exist here", "use `else` for all the other values"),
            (Tok::Sym("<" | "<=" | ">" | ">=" | "==" | "!="), _) => {
                return err_hint(at, "a `match` only looks for equal values", "write `1 to 10`, or use `if` for other tests")
            }
            _ => {}
        }
        let mut values = vec![self.expr()?];
        while self.eat(",") {
            values.push(self.expr()?);
        }
        let line = self.i + self.is(":") as usize;
        if self.toks[line].0 == Tok::Line && self.toks[line + 1].0 != Tok::Indent {
            let hint = "put the lines below it 4 spaces to the right. Several values go on the same line: 1, 2, 3";
            return err_hint(at, "nothing says what to do for this value", hint);
        }
        Ok(Case { values, body: self.block("a value")? })
    }

    fn check_target(&self, e: &Expr) -> Res<()> {
        match &e.kind {
            Kind::Name(_) | Kind::Field(..) => Ok(()),
            Kind::Index(_, i) if !matches!(i.kind, Kind::Range(..)) => Ok(()),
            _ => err_hint(e.at, "I can't give a value to this", "on the left of = put a name, like `x = 5`"),
        }
    }

    fn if_rest(&mut self) -> Res<Do> {
        let c = self.expr()?;
        let yes = self.block("`if`")?;
        let at = self.at();
        let more = self.eat_word("elif");
        if more || self.eat_word("else") {
            if more || self.eat_word("if") {
                self.chain += 1;
                if self.chain > 500 {
                    return err_hint(at, "too many `elif` in a row", "use a `match`, a map, or several functions");
                }
                let k = self.if_rest()?;
                self.chain -= 1;
                return Ok(Do::If(c, yes, vec![Stmt { at, kind: k }]));
            }
            return Ok(Do::If(c, yes, self.block("`else`")?));
        }
        Ok(Do::If(c, yes, vec![]))
    }

    // From loosest to tightest: or, and, not, comparisons, to, + -, * /, unary -, **, call.
    fn expr(&mut self) -> Res<Expr> {
        let a = self.or()?;
        let at = self.at();
        if !self.eat_word("if") {
            return Ok(a);
        }
        let test = self.or()?;
        if !self.eat_word("else") {
            return err_hint(self.at(), format!("I expected `else` here, but found {}", self.found()), "a if test else b");
        }
        self.depth += 1;
        let b = self.expr()?;
        self.depth -= 1;
        Ok(self.mk(at, Kind::Pick(Box::new(test), Box::new(a), Box::new(b))))
    }
    fn or(&mut self) -> Res<Expr> {
        self.depth += 1;
        if self.depth > 400 {
            return err(self.at(), "this is too complicated, split it in several lines");
        }
        let mut l = self.and()?;
        while self.is_word("or") {
            let at = self.at();
            self.next();
            let r = self.and()?;
            l = self.mk(at, Kind::Or(Box::new(l), Box::new(r)));
        }
        self.depth -= 1;
        Ok(l)
    }
    fn and(&mut self) -> Res<Expr> {
        let mut l = self.not()?;
        while self.is_word("and") {
            let at = self.at();
            self.next();
            let r = self.not()?;
            l = self.mk(at, Kind::And(Box::new(l), Box::new(r)));
        }
        Ok(l)
    }
    fn not(&mut self) -> Res<Expr> {
        let at = self.at();
        let mut n = 0;
        while self.eat_word("not") {
            n += 1;
        }
        let mut e = self.compare()?;
        for _ in 0..n {
            e = self.mk(at, Kind::Not(Box::new(e)));
        }
        Ok(e)
    }
    fn compare(&mut self) -> Res<Expr> {
        let l = self.range()?;
        let Some((mut e, mut last)) = self.compare_one(l)? else { unreachable!() };
        // 1 < x < 10
        while let Some(right) = last.take() {
            let at = self.at();
            let again = matches!(self.peek(), Tok::Sym("==" | "!=" | "<" | "<=" | ">" | ">="));
            if !again {
                break;
            }
            let Some(again) = self.twice(&right) else {
                return err_hint(at, "too many comparisons in a row", "put the value in the middle in a variable first");
            };
            let Some((next, l2)) = self.compare_one(again)? else { unreachable!() };
            last = l2;
            e = self.mk(at, Kind::And(Box::new(e), Box::new(next)));
        }
        Ok(e)
    }
    /// A copy of something that can be worked out twice: it changes nothing, and gives the same result.
    fn twice(&mut self, e: &Expr) -> Option<Expr> {
        let mut copy = |e: &Expr| self.twice(e).map(Box::new);
        let kind = match &e.kind {
            k @ (Kind::Name(_) | Kind::SelfRef | Kind::Int(_) | Kind::Dec(_) | Kind::Text(_) | Kind::Bool(_)) => k.clone(),
            Kind::Field(o, n) => Kind::Field(copy(o)?, n.clone()),
            Kind::Index(o, i) => Kind::Index(copy(o)?, copy(i)?),
            Kind::Neg(a) => Kind::Neg(copy(a)?),
            Kind::Bin(op, a, b) => Kind::Bin(*op, copy(a)?, copy(b)?),
            _ => return None,
        };
        Some(self.mk(e.at, kind))
    }
    #[allow(clippy::type_complexity)]
    fn compare_one(&mut self, l: Expr) -> Res<Option<(Expr, Option<Expr>)>> {
        let at = self.at();
        let op = match self.peek() {
            Tok::Sym("==") => Op::Eq,
            Tok::Sym("!=") => Op::Ne,
            Tok::Sym("<") => Op::Lt,
            Tok::Sym("<=") => Op::Le,
            Tok::Sym(">") => Op::Gt,
            Tok::Sym(">=") => Op::Ge,
            Tok::Name(n) if n == "in" => {
                self.next();
                let r = self.range()?;
                return Ok(Some((self.mk(at, Kind::In(Box::new(l), Box::new(r))), None)));
            }
            Tok::Name(n) if n == "not" && matches!(&self.toks[self.i + 1].0, Tok::Name(m) if m == "in") => {
                self.next();
                self.next();
                let r = self.range()?;
                let e = self.mk(at, Kind::In(Box::new(l), Box::new(r)));
                return Ok(Some((self.mk(at, Kind::Not(Box::new(e))), None)));
            }
            Tok::Name(n) if n == "is" => return err_hint(at, "`is` doesn't exist here", "use == to compare"),
            _ => return Ok(Some((l, None))),
        };
        self.next();
        let r = self.range()?;
        let copy = r.clone();
        Ok(Some((self.mk(at, Kind::Bin(op, Box::new(l), Box::new(r))), Some(copy))))
    }
    fn range(&mut self) -> Res<Expr> {
        let l = self.sum()?;
        if !self.is_word("to") {
            return Ok(l);
        }
        let at = self.at();
        self.next();
        let r = self.sum()?;
        let step = if self.eat_word("step") { Some(Box::new(self.sum()?)) } else { None };
        Ok(self.mk(at, Kind::Range(Box::new(l), Box::new(r), step)))
    }
    fn sum(&mut self) -> Res<Expr> {
        let mut l = self.product()?;
        loop {
            let op = match self.peek() {
                Tok::Sym("+") => Op::Add,
                Tok::Sym("-") => Op::Sub,
                _ => return Ok(l),
            };
            let at = self.at();
            self.next();
            let r = self.product()?;
            l = self.mk(at, Kind::Bin(op, Box::new(l), Box::new(r)));
        }
    }
    fn product(&mut self) -> Res<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = match self.peek() {
                Tok::Sym("*") => Op::Mul,
                Tok::Sym("/") => Op::Div,
                Tok::Sym("//") => Op::IDiv,
                Tok::Sym("%") => Op::Mod,
                _ => return Ok(l),
            };
            let at = self.at();
            self.next();
            let r = self.unary()?;
            l = self.mk(at, Kind::Bin(op, Box::new(l), Box::new(r)));
        }
    }
    fn unary(&mut self) -> Res<Expr> {
        let at = self.at();
        if self.eat("-") {
            self.depth += 1;
            if self.depth > 400 {
                return err(at, "too many `-` in a row");
            }
            let e = self.unary()?;
            self.depth -= 1;
            return Ok(self.mk(at, Kind::Neg(Box::new(e))));
        }
        let l = self.postfix()?;
        let at = self.at();
        if self.eat("**") {
            self.depth += 1;
            if self.depth > 400 {
                return err(at, "too many `**` in a row");
            }
            let r = self.unary()?;
            self.depth -= 1;
            return Ok(self.mk(at, Kind::Bin(Op::Pow, Box::new(l), Box::new(r))));
        }
        Ok(l)
    }
    fn args(&mut self) -> Res<Args> {
        self.expect("(")?;
        let mut a = Args::default();
        while !self.is(")") {
            let at = self.at();
            if let (Tok::Name(n), Some((Tok::Sym("="), _))) = (self.peek().clone(), self.toks.get(self.i + 1)) {
                self.next();
                self.next();
                if a.named.iter().any(|x| x.0 == n) {
                    return err(at, format!("`{n}` is there twice"));
                }
                a.named.push((n, self.expr()?));
            } else {
                if !a.named.is_empty() {
                    return err(at, "values without a name must come first");
                }
                a.list.push(self.expr()?);
            }
            if !self.eat(",") {
                break;
            }
        }
        if !self.is(")") {
            return err_hint(self.at(), format!("I expected `,` or `)` here, but found {}", self.found()), "separate the values with ,");
        }
        self.next();
        Ok(a)
    }
    fn postfix(&mut self) -> Res<Expr> {
        let mut e = self.atom()?;
        loop {
            let at = self.at();
            if self.eat(".") {
                let nat = self.at();
                let Tok::Name(n) = self.next() else { return err(nat, "I expected a name after the dot") };
                e = if self.is("(") {
                    let a = self.args()?;
                    self.mk(nat, Kind::Method(Box::new(e), n, a))
                } else {
                    self.mk(nat, Kind::Field(Box::new(e), n))
                };
            } else if self.is("[") {
                self.next();
                let i = self.expr()?;
                if self.is(":") {
                    return err_hint(self.at(), "to take a part, use `to`", "like names[0 to 2]");
                }
                self.expect("]")?;
                e = self.mk(at, Kind::Index(Box::new(e), Box::new(i)));
            } else if self.is("(") {
                if !matches!(e.kind, Kind::Name(_) | Kind::Field(..) | Kind::Index(..) | Kind::Call(..) | Kind::Method(..) | Kind::CallIt(..) | Kind::Pick(..)) {
                    return err(at, "only a function name can be followed by ( )");
                }
                let a = self.args()?;
                e = self.mk(at, Kind::CallIt(Box::new(e), a));
            } else {
                return Ok(e);
            }
        }
    }
    fn atom(&mut self) -> Res<Expr> {
        let at = self.at();
        match self.peek().clone() {
            Tok::Int(v) => {
                self.next();
                Ok(self.mk(at, Kind::Int(v)))
            }
            Tok::Dec(v) => {
                self.next();
                Ok(self.mk(at, Kind::Dec(v)))
            }
            Tok::Str(parts) => {
                self.next();
                if let [Part::Text(s)] = parts.as_slice() {
                    return Ok(self.mk(at, Kind::Text(s.clone())));
                }
                let mut out = vec![];
                for p in parts {
                    match p {
                        Part::Text(s) => out.push(self.mk(at, Kind::Text(s))),
                        Part::Code(toks) => {
                            let mut sub = Parser { toks, i: 0, ids: self.ids, depth: self.depth, chain: self.chain, own_match: self.own_match, own_pass: false };
                            let e = sub.expr()?;
                            if *sub.peek() != Tok::End {
                                return err_hint(
                                    sub.at(),
                                    format!("I didn't expect {} inside {{ }}", sub.found()),
                                    "write \\{ if you want a real {",
                                );
                            }
                            self.ids = sub.ids;
                            out.push(e);
                        }
                    }
                }
                Ok(self.mk(at, Kind::Interp(out)))
            }
            Tok::Name(n) => {
                self.next();
                match n.as_str() {
                    "true" | "false" => return Ok(self.mk(at, Kind::Bool(n == "true"))),
                    "True" | "False" => {
                        return err_hint(at, format!("`{n}` doesn't exist here"), format!("write `{}`", n.to_lowercase()))
                    }
                    "None" | "null" | "nil" => {
                        return err_hint(at, format!("`{n}` doesn't exist here"), "give a real value, like 0, \"\" or []")
                    }
                    "self" => return Ok(self.mk(at, Kind::SelfRef)),
                    "func" => return err_hint(at, "a function can't be made here", "make it above, with a name, then write this name here"),
                    "lambda" if starts(self.peek()) => {
                        return err_hint(at, "`lambda` doesn't exist here", "make a function above, with a name, then write this name here")
                    }
                    "match" if !self.own_match && starts(self.peek()) => {
                        return err_hint(at, "a `match` gives no value", "put `match` alone on its line, and `name = ...` under each value")
                    }
                    _ if KEYWORDS.contains(&n.as_str()) => return err(at, format!("I didn't expect `{n}` here")),
                    _ => {}
                }
                if self.is("(") {
                    let a = self.args()?;
                    return Ok(self.mk(at, Kind::Call(n, a)));
                }
                if n == "parallel" && self.is("[") {
                    let start = self.i;
                    let list = self.atom()?;
                    if matches!(list.kind, Kind::Each(..)) {
                        return Ok(self.mk(at, Kind::Parallel(Box::new(list))));
                    }
                    self.i = start; // a list named parallel
                }
                if n == "parallel" && matches!(self.peek(), Tok::Name(x) if x == "for") {
                    return err_hint(at, "`parallel` goes in front of a list", "results = parallel [work(x) for x in list]");
                }
                Ok(self.mk(at, Kind::Name(n)))
            }
            Tok::Sym("(") => {
                self.next();
                let e = self.expr()?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::Sym("[") => {
                self.next();
                let mut v = vec![];
                while !self.is("]") {
                    v.push(self.expr()?);
                    if v.len() == 1 && self.eat_word("for") {
                        let mut names = vec![];
                        loop {
                            let n = self.name("a name")?;
                            self.ids += 1;
                            names.push((n, self.ids));
                            if !self.eat(",") {
                                break;
                            }
                        }
                        if names.len() > 2 {
                            return err(at, "`for` can have one or two names, not more");
                        }
                        if !self.eat_word("in") {
                            return err_hint(self.at(), format!("I expected `in` here, but found {}", self.found()), "[x * 2 for x in list]");
                        }
                        let list = self.or()?;
                        let test = if self.eat_word("if") { Some(Box::new(self.or()?)) } else { None };
                        self.expect("]")?;
                        return Ok(self.mk(at, Kind::Each(Box::new(v.pop().unwrap()), names, Box::new(list), test)));
                    }
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("]")?;
                Ok(self.mk(at, Kind::List(v)))
            }
            Tok::Sym("{") => {
                self.next();
                let mut v = vec![];
                while !self.is("}") {
                    let k = self.expr()?;
                    self.expect(":")?;
                    v.push((k, self.expr()?));
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("}")?;
                Ok(self.mk(at, Kind::Map(v)))
            }
            _ => err(at, format!("I expected a value here, but found {}", self.found())),
        }
    }
}
