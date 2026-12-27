//! `coli step --debugger`: step by step for editors, that speak the Debug Adapter Protocol
//! (https://microsoft.github.io/debug-adapter-protocol): JSON messages on the standard input and output.
//! The steps themselves are those of step.rs.

use crate::gen::{walk, Node};
use crate::json::Cut;
use crate::run::{Run, V};
use crate::step::{Go, Real, Screen};
use crate::syntax::{Files, Pos};
use crate::tree::quote;
use crate::{check, language, step, syntax};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// A message, as "arguments.breakpoints.0.line" -> "12".
type Message = HashMap<String, String>;

fn parse(text: &str) -> Option<Message> {
    let mut cut = Cut::new(text);
    cut.all().ok()?;
    let mut out = Message::new();
    // where we are: the names, and for a list the number of the next item
    let mut path: Vec<(String, Option<usize>)> = vec![];
    let mut key = String::new();
    for piece in &cut.out {
        let (kind, value) = piece.split_at(1);
        if kind == "k" {
            key = value.into();
            continue;
        }
        if kind == "]" {
            path.pop();
            continue;
        }
        let name = match path.last_mut() {
            Some((above, Some(n))) => {
                *n += 1;
                format!("{above}{}.", *n - 1)
            }
            Some((above, None)) => format!("{above}{key}."),
            None => String::new(),
        };
        match kind {
            "{" => path.push((name, None)),
            "[" => path.push((name, Some(0))),
            _ => drop(out.insert(name.trim_end_matches('.').into(), value.into())),
        }
    }
    Some(out)
}
/// The messages of the editor, from another thread: it can ask for a pause while the program runs.
fn listen() -> Receiver<Message> {
    let (tell, news) = channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        loop {
            let mut size = 0;
            loop {
                let mut line = String::new();
                if input.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                if line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    size = n.trim().parse().unwrap_or(0);
                }
            }
            let mut b = vec![0; size];
            if size > 1 << 26 || input.read_exact(&mut b).is_err() {
                return;
            }
            if parse(&String::from_utf8_lossy(&b)).is_some_and(|m| tell.send(m).is_err()) {
                return;
            }
        }
    });
    news
}

fn text(t: &str) -> String {
    let mut s = String::new();
    quote(t, &mut s);
    s
}

/// What a number given to the editor means: all the variables of a function, or what is in a value.
enum Known {
    Call(usize),
    Value(V),
}
struct Editor {
    news: Receiver<Message>,
    count: usize,
    files: Files,
    /// The lines that do something, and those where the user wants to stop.
    lines: HashSet<(u32, u32)>,
    marks: HashSet<(u32, u32)>,
    /// How much the program showed since its start, and how much the editor already got.
    shown: usize,
    sent: usize,
    why: &'static str,
    known: Vec<Known>,
    over: bool,
}
impl Editor {
    fn send(&mut self, what: String) {
        self.count += 1;
        let m = format!("{{\"seq\":{},{what}}}", self.count);
        let mut out = std::io::stdout().lock();
        let _ = write!(out, "Content-Length: {}\r\n\r\n{m}", m.len()).and_then(|_| out.flush());
    }
    fn event(&mut self, name: &str, body: &str) {
        self.send(format!("\"type\":\"event\",\"event\":\"{name}\",\"body\":{{{body}}}"));
    }
    fn answer(&mut self, m: &Message, body: &str) {
        let (seq, command) = (get(m, "seq"), text(get(m, "command")));
        self.send(format!("\"type\":\"response\",\"request_seq\":{},\"success\":true,\"command\":{command},\"body\":{{{body}}}", if seq.is_empty() { "0" } else { seq }));
    }
    fn refuse(&mut self, m: &Message, why: &str) {
        let (seq, command) = (get(m, "seq"), text(get(m, "command")));
        self.send(format!("\"type\":\"response\",\"request_seq\":{},\"success\":false,\"command\":{command},\"message\":{}", if seq.is_empty() { "0" } else { seq }, text(why)));
    }
    fn say(&mut self, kind: &str, t: &str) {
        self.event("output", &format!("\"category\":\"{kind}\",\"output\":{}", text(t)));
    }

    fn set_marks(&mut self, m: &Message) {
        let path = PathBuf::from(get(m, "arguments.source.path"));
        let path = path.canonicalize().unwrap_or(path);
        let file = self.files.paths.iter().position(|p| *p == path).map(|i| i as u32);
        self.marks.retain(|k| Some(k.0) != file);
        let mut all = vec![];
        for i in 0.. {
            let Some(line) = m.get(&format!("arguments.breakpoints.{i}.line")).and_then(|l| l.parse::<u32>().ok()) else { break };
            // on an empty line or a comment: the next line that does something
            let real = file.and_then(|f| self.lines.iter().filter(|l| l.0 == f && l.1 >= line).min().copied());
            all.push(match real {
                Some(l) => {
                    self.marks.insert(l);
                    format!("{{\"verified\":true,\"line\":{}}}", l.1)
                }
                None => format!("{{\"verified\":false,\"line\":{line}}}"),
            });
        }
        self.answer(m, &format!("\"breakpoints\":[{}]", all.join(",")));
    }
    fn remember(&mut self, v: &V, run: &Run<Real>) -> usize {
        if run.inside(v, 1).is_empty() {
            return 0;
        }
        self.known.push(Known::Value(v.clone()));
        self.known.len()
    }
    /// A variable or what is inside, like `player.life`.
    fn find(run: &Run<Real>, frame: usize, name: &str) -> Option<V> {
        let mut parts = name.trim().split('.');
        let first = parts.next()?;
        let of = |call: usize| run.variables(call).into_iter().find(|v| v.0 == first).map(|v| v.1);
        let start = of(frame).or_else(|| of(0))?;
        parts.try_fold(start, |v, p| run.inside(&v, 1000).into_iter().find(|x| x.0 == p).map(|x| x.1))
    }

    /// Answers a message. The result is what the program must do now.
    fn handle(&mut self, m: &Message, now: Option<(&Run<Real>, Pos)>) -> Option<Go> {
        let number = |name: &str| get(m, name).parse::<usize>().unwrap_or(0);
        let command = get(m, "command");
        match (command, now) {
            ("setBreakpoints", _) => self.set_marks(m),
            ("threads", _) => self.answer(m, "\"threads\":[{\"id\":1,\"name\":\"Colibri\"}]"),
            ("disconnect" | "terminate", _) => {
                self.answer(m, "");
                self.over = true;
                return Some(Go::Quit);
            }
            ("continue" | "next" | "stepIn" | "stepOut" | "stepBack" | "reverseContinue", Some(_)) => {
                self.answer(m, if command == "continue" { "\"allThreadsContinued\":true" } else { "" });
                self.known.clear();
                self.why = "step";
                return Some(match command {
                    "next" => Go::Next,
                    "stepIn" => Go::Into,
                    "stepOut" => Go::Out,
                    "stepBack" => Go::Back,
                    "reverseContinue" => Go::BackToMark,
                    _ => Go::On(None),
                });
            }
            ("pause", _) => {
                self.answer(m, "");
                self.why = "pause";
            }
            ("stackTrace", Some((run, at))) => {
                let mut at = at;
                let mut frames = vec![];
                let calls = run.calls();
                for (i, (name, from)) in calls.iter().enumerate().rev().take(200) {
                    frames.push(self.frame(i + 1, name, at));
                    at = *from;
                }
                if calls.len() <= 200 {
                    frames.push(self.frame(0, &language::say("the main program"), at));
                }
                self.answer(m, &format!("\"stackFrames\":[{}],\"totalFrames\":{}", frames.join(","), frames.len()));
            }
            ("scopes", Some(_)) => {
                let call = number("arguments.frameId").saturating_sub(1);
                let mut all = vec![];
                for (c, name) in [(call, "Variables"), (0, "The main program")] {
                    if c == 0 && !all.is_empty() && call == 0 {
                        break;
                    }
                    self.known.push(Known::Call(c));
                    all.push(format!("{{\"name\":{},\"variablesReference\":{},\"expensive\":false}}", text(&language::say(name)), self.known.len()));
                }
                self.answer(m, &format!("\"scopes\":[{}]", all.join(",")));
            }
            ("variables", Some((run, _))) => {
                let all = match self.known.get(number("arguments.variablesReference").wrapping_sub(1)) {
                    Some(Known::Call(c)) => run.variables(*c),
                    Some(Known::Value(v)) => run.inside(v, 1000),
                    None => vec![],
                };
                let all: Vec<String> = all.iter().map(|(name, v)| format!("{{\"name\":{},\"value\":{},\"variablesReference\":{}}}", text(name), text(&run.brief(v, 300)), self.remember(v, run))).collect();
                self.answer(m, &format!("\"variables\":[{}]", all.join(",")));
            }
            ("evaluate", Some((run, _))) => match Self::find(run, number("arguments.frameId").saturating_sub(1).min(run.depth()), get(m, "arguments.expression")) {
                Some(v) => {
                    let inside = self.remember(&v, run);
                    self.answer(m, &format!("\"result\":{},\"variablesReference\":{inside}", text(&run.brief(&v, 2000))));
                }
                None => self.refuse(m, &language::say("this is not a variable that has a value here")),
            },
            ("configurationDone" | "setExceptionBreakpoints", _) => self.answer(m, ""),
            _ => self.refuse(m, &language::say("not now: the program is running")),
        }
        None
    }
    fn frame(&self, call: usize, name: &str, at: Pos) -> String {
        let path = &self.files.paths[at.file as usize];
        let short = path.file_name().unwrap_or_default().to_string_lossy();
        format!("{{\"id\":{},\"name\":{},\"line\":{},\"column\":1,\"source\":{{\"name\":{},\"path\":{}}}}}", call + 1, text(name), at.line, text(&short), text(&crate::plain(path.clone()).to_string_lossy()))
    }
}
fn get<'m>(m: &'m Message, name: &str) -> &'m str {
    m.get(name).map_or("", |v| v)
}

impl Screen for Editor {
    fn stopped(&mut self, run: &Run<Real>, at: Pos, problem: Option<&str>) -> Go {
        if self.over {
            return Go::Quit;
        }
        let why = match problem {
            Some(p) => format!("\"reason\":\"exception\",\"text\":{}", text(p)),
            None if self.why != "entry" && self.marks.contains(&(at.file, at.line)) => "\"reason\":\"breakpoint\"".into(),
            None => format!("\"reason\":\"{}\"", self.why),
        };
        if let Some(p) = problem {
            self.say("stderr", &format!("{p}\n"));
        }
        self.known.clear();
        self.event("stopped", &format!("{why},\"threadId\":1,\"allThreadsStopped\":true"));
        loop {
            let Ok(m) = self.news.recv() else { return Go::Quit };
            if let Some(go) = self.handle(&m, Some((run, at))) {
                return go;
            }
        }
    }
    fn too_far(&mut self, problem: &str) {
        self.say("stderr", &format!("{problem}\n"));
    }
    fn ended(&mut self, _: &Run<Real>) -> Go {
        Go::Quit
    }
    fn ask(&mut self, _: &str) -> Option<String> {
        self.say("console", &(language::say("The program asks something: write your answer below, in the debug console.") + "\n"));
        loop {
            let m = self.news.recv().ok()?;
            if get(&m, "command") == "evaluate" && get(&m, "arguments.context") == "repl" {
                self.answer(&m, "\"result\":\"\",\"variablesReference\":0");
                return m.get("arguments.expression").cloned();
            }
            if self.handle(&m, None).is_some() {
                return None;
            }
        }
    }
    fn hurry(&mut self) -> bool {
        let before = self.why;
        self.why = "";
        while let Ok(m) = self.news.try_recv() {
            self.handle(&m, None);
        }
        if self.why.is_empty() {
            self.why = before;
        }
        self.why == "pause" || self.over
    }
    fn is_marked(&self, at: Pos) -> bool {
        self.marks.contains(&(at.file, at.line))
    }
    fn begin(&mut self) {
        self.shown = 0;
    }
    /// After a step back, the program shows again what the editor already has.
    fn out(&mut self, t: &str) {
        let start = self.shown;
        self.shown += t.len();
        if self.shown > self.sent {
            let new = t.get(self.sent.saturating_sub(start)..).unwrap_or(t).to_string();
            self.sent = self.shown;
            self.say("stdout", &new);
        }
    }
}

pub fn start() {
    step::our_mistake(|t| {
        for m in [format!("\"event\":\"output\",\"body\":{{\"category\":\"stderr\",\"output\":{}}}", text(&format!("{t}\n"))), "\"event\":\"terminated\"".into()] {
            let m = format!("{{\"seq\":0,\"type\":\"event\",{m}}}");
            print!("Content-Length: {}\r\n\r\n{m}", m.len());
        }
    });
    let mut e = Editor { news: listen(), count: 0, files: Files::default(), lines: HashSet::new(), marks: HashSet::new(), shown: 0, sent: 0, why: "entry", known: vec![], over: false };
    let mut program = None;
    let mut entry = 1;
    let mut args = vec![];
    while let Ok(m) = e.news.recv() {
        match get(&m, "command") {
            "initialize" => e.answer(&m, "\"supportsConfigurationDoneRequest\":true,\"supportsStepBack\":true,\"supportsEvaluateForHovers\":true,\"supportsTerminateRequest\":true"),
            "launch" => {
                let file = get(&m, "arguments.program").to_string();
                entry = (get(&m, "arguments.stopOnEntry") != "false") as usize;
                args = (0..).map_while(|i| m.get(&format!("arguments.args.{i}")).cloned()).collect();
                if let Some(folder) = Path::new(&file).parent().filter(|p| p.is_dir()) {
                    let _ = std::env::set_current_dir(folder);
                }
                let mut files = Files::default();
                let checked = syntax::parse(&mut files, Path::new(&file)).and_then(check::check);
                let problem = match &checked {
                    Ok(c) => step::cannot(c, &files).map(|w| language::say(&format!("`{w}` doesn't work step by step"))),
                    Err(p) => Some(language::say(&format!("Error in {}, line {}: {}", files.names.get(p.file as usize).unwrap_or(&file), p.line, p.msg))),
                };
                let (Ok(c), None) = (checked, &problem) else {
                    e.refuse(&m, &problem.unwrap_or_default());
                    e.event("terminated", "");
                    continue;
                };
                if get(&m, "arguments.noDebug") == "true" {
                    entry = 0;
                } else {
                    e.lines = lines(&c);
                }
                e.why = if entry == 1 { "entry" } else { "step" };
                e.files = files;
                program = Some(c);
                e.answer(&m, "");
                if step::has_window(&e.files) {
                    e.say("console", &(language::say(step::WINDOW) + "\n"));
                }
                e.event("initialized", "");
            }
            "configurationDone" => {
                e.answer(&m, "");
                let Some(c) = program.take() else { continue };
                let names = e.files.names.clone();
                step::walk(&c, &names, &mut e, &args, entry);
                if !e.over {
                    e.event("exited", "\"exitCode\":0");
                    e.event("terminated", "");
                }
            }
            _ => {
                e.handle(&m, None);
                if e.over {
                    return;
                }
            }
        }
        if e.over {
            return;
        }
    }
}
/// The lines where a program can stop.
fn lines(c: &check::Checker) -> HashSet<(u32, u32)> {
    let mut all = HashSet::new();
    let mut look = |n: Node| {
        if let Node::Stmt(s) = n {
            all.insert((s.at.file, s.at.line));
        }
    };
    let program = c.program();
    walk(&program.main, &mut look);
    program.funcs.iter().for_each(|f| walk(&f.body, &mut look));
    program.things.iter().flat_map(|t| &t.methods).for_each(|f| walk(&f.body, &mut look));
    all
}
