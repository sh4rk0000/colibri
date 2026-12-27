//! `coli tidy`: puts a program in the standard form. Only spaces and empty lines change: no line
//! is cut or joined, and what was lined up on purpose (comments, tables) stays lined up.

use crate::syntax::{self, Res, Tok, KEYWORDS};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Columns start at 0. `old` is where it was, `new` where it goes.
struct Cell {
    text: String,
    old: usize,
    old_end: usize,
    new: usize,
    /// spaces before it, in the standard form
    gap: usize,
    /// more spaces than that
    wide: bool,
    /// what it is: only cells of the same kind are lined up
    kind: String,
    left: usize,
    right: usize,
}
struct Note {
    text: String,
    old: usize,
    /// spaces between the code and the comment
    gap: usize,
    group: Option<usize>,
}
enum Place {
    /// how many blocks we are in
    Block(usize),
    /// inside this bracket, opened on a line above
    Inside(usize),
    /// starts with the end of this bracket
    Close(usize),
}
/// A line. One without cells is only a comment.
struct Row {
    place: Place,
    old: usize,
    /// a comment that starts exactly where its block does
    exact: bool,
    cells: Vec<Cell>,
    note: Option<Note>,
    /// an empty line comes before
    blank: bool,
}
struct Bracket {
    row: usize,
    cell: usize,
    old: usize,
    /// something follows on the same line
    full: bool,
    /// the leftmost of the lines inside
    min: usize,
}

const KNOWN: &[&str] = &[
    "", "**=", "//=", "**", "//", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "+", "-", "*", "/", "%", "<", ">", "=", "(", ")", "[",
    "]", "{", "}", ",", ":",
];

fn sym(t: Option<&Tok>) -> &str {
    match t {
        Some(Tok::Sym(s)) => s,
        _ => "",
    }
}
fn tab(col: usize) -> usize {
    (col / 4 + 1) * 4
}
/// Where a text that starts at `start` ends: a long text has several lines.
fn end(start: usize, text: &str) -> usize {
    match text.rsplit_once('\n') {
        Some((_, last)) => last.chars().count(),
        None => start + text.chars().count(),
    }
}

/// Is it `parallel [x for x in list]`, and not the list `parallel`? `i` is the place of the `[`.
fn makes_a_list(words: &[(Tok, usize, usize)], i: usize) -> bool {
    let mut depth = 0;
    for (t, ..) in &words[i..] {
        match t {
            Tok::Sym("(" | "[" | "{") => depth += 1,
            Tok::Sym(")" | "]" | "}") => depth -= 1,
            Tok::Name(n) if n == "for" && depth == 1 => return true,
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    false
}

fn read(src: &[char], words: &[(Tok, usize, usize)]) -> (Vec<Row>, Vec<Bracket>) {
    let mut rows: Vec<Row> = vec![];
    let mut brackets: Vec<Bracket> = vec![];
    let mut open: Vec<usize> = vec![]; // the brackets we are in
    let mut blocks = vec![0]; // the old column of each block
    let (mut pos, mut col, mut lines, mut same_row) = (0, 0, 0, false);
    let mut before: Option<&Tok> = None;
    let mut value = false; // is there a value just before? then `-` is a subtraction, and `(` a call
    let mut glue = false; // after the `-` of -5
    let own_match = syntax::has_func(words.iter().map(|w| &w.0), "match");
    for (i, (tok, from, to)) in words.iter().enumerate() {
        while pos < *from {
            match src[pos] {
                '\n' => (col, lines, same_row, glue) = (0, lines + 1, false, false),
                '\t' => col = tab(col),
                '\r' => {}
                '#' => {
                    let stop = src[pos..].iter().position(|c| *c == '\n').map_or(src.len(), |n| pos + n);
                    let text: String = src[pos..stop].iter().collect::<String>().trim_end().into();
                    pos = stop;
                    let mut note = Note { text, old: col, gap: 0, group: None };
                    if same_row {
                        let row = rows.last_mut().unwrap();
                        note.gap = col - row.cells.last().unwrap().old_end;
                        row.note = Some(note);
                        continue;
                    }
                    let mut widths = blocks.clone();
                    if *tok == Tok::Indent {
                        let start = src[..*from].iter().rposition(|c| *c == '\n').map_or(0, |n| n + 1);
                        widths.push(src[start..*from].iter().fold(0, |w, c| if *c == '\t' { tab(w) } else { w + 1 }));
                    }
                    let level = widths.iter().rposition(|w| *w <= col).unwrap_or(0);
                    let place = open.last().map_or(Place::Block(level), |b| Place::Inside(*b));
                    let exact = open.is_empty() && widths[level] == col;
                    rows.push(Row { place, old: col, exact, cells: vec![], note: Some(note), blank: lines > 1 && !rows.is_empty() });
                    lines = 0;
                    continue;
                }
                _ => col += 1,
            }
            pos += 1;
        }
        match tok {
            Tok::Indent => blocks.push(col),
            Tok::Dedent => drop(blocks.pop()),
            Tok::Line => (before, value) = (None, false),
            _ => {}
        }
        if from == to {
            continue;
        }
        let (a, b) = (sym(before), sym(Some(tok)));
        let closes = matches!(b, ")" | "]" | "}");
        if !same_row {
            let place = match open.last() {
                Some(b) if closes => Place::Close(*b),
                Some(b) => Place::Inside(*b),
                None => Place::Block(blocks.len() - 1),
            };
            if let Place::Inside(b) = place {
                let b = &mut brackets[b];
                if !b.full || col <= b.old {
                    b.min = b.min.min(col);
                }
            }
            rows.push(Row { place, old: col, exact: false, cells: vec![], note: None, blank: lines > 1 && !rows.is_empty() });
        }
        let word = match tok {
            Tok::Name(n) => n.as_str(),
            _ => "",
        };
        // the word of the language, or a name of the program?
        let is_match = word == "match" && !same_row && syntax::is_match(words[i + 1..].iter().map(|w| &w.0), own_match);
        let next_value = match tok {
            _ if is_match => false,
            Tok::Name(n) => a == "." || !value && (!KEYWORDS.contains(&word) || matches!(n.as_str(), "true" | "false" | "self")),
            Tok::Sym(_) => closes,
            _ => true,
        };
        let text: String = src[*from..*to].iter().collect();
        let row_at = rows.len() - 1;
        let row = &mut rows[row_at];
        let old_end = end(col, &text);
        if glue {
            let c = row.cells.last_mut().unwrap();
            c.text += &text;
            c.old_end = old_end;
        } else {
            let old_gap = row.cells.last().map_or(0, |c| col - c.old_end);
            let gap = if matches!(b, ")" | "]" | "}" | "," | ":" | ".") || matches!(a, "(" | "[" | "{" | ".") || row.cells.is_empty() {
                0
            } else if matches!(b, "(" | "[") && value {
                usize::from(matches!(before, Some(Tok::Name(n)) if n == "parallel") && b == "[" && makes_a_list(words, i))
            } else if KNOWN.contains(&a) && KNOWN.contains(&b) {
                1
            } else {
                old_gap.min(1) // a sign that this file doesn't know: like it was
            };
            let kind = match (tok, before) {
                _ if row.cells.is_empty() && !matches!(row.place, Place::Inside(_)) => String::new(), // blocks decide for it
                (Tok::Sym("="), _) => "=".into(),
                (Tok::Sym(")" | "]" | "}" | "," | ":" | "."), _) => b.into(),
                (Tok::Sym("+=" | "-=" | "*=" | "/=" | "//=" | "%=" | "**="), _) => "=".into(),
                (Tok::Sym(s), _) if value && !matches!(*s, "(" | "[" | "{") => "op".into(),
                (Tok::Name(n), _) if !next_value => n.clone(),
                (_, Some(Tok::Sym("(" | "[" | "{"))) => "first".into(),
                _ if row.cells.is_empty() => "first".into(),
                (_, Some(Tok::Sym(s))) => format!("after {s}"),
                (_, Some(Tok::Name(n))) => format!("after {n}"),
                _ => String::new(),
            };
            let wide = old_gap > gap;
            row.cells.push(Cell { text, old: col, old_end, new: 0, gap, wide, kind, left: 0, right: 0 });
        }
        glue = b == "-" && !value;
        if let (Some(o), false) = (open.last(), closes) {
            brackets[*o].full |= brackets[*o].row == row_at;
        }
        if closes {
            open.pop();
        } else if matches!(b, "(" | "[" | "{") {
            open.push(brackets.len());
            brackets.push(Bracket { row: row_at, cell: row.cells.len() - 1, old: old_end - 1, full: false, min: usize::MAX });
        }
        (pos, col, lines, same_row) = (*to, old_end, 0, true);
        (before, value) = (Some(tok), next_value);
    }
    (rows, brackets)
}

/// Finds what was lined up on purpose: things of the same kind in the same column (or that end in
/// the same column, like numbers) of two lines that follow each other, with more spaces than needed.
fn line_up(rows: &mut [Row], brackets: &[Bracket]) -> usize {
    let mut sizes: Vec<usize> = vec![];
    let mut last: Option<usize> = None;
    for r in 0..rows.len() {
        let (above, here) = rows.split_at_mut(r);
        let row = &mut here[0];
        if row.blank && matches!(row.place, Place::Block(_)) {
            last = None;
        }
        if row.cells.is_empty() {
            continue;
        }
        if let Place::Inside(b) = row.place {
            let b = &brackets[b];
            row.cells[0].wide = row.old > if b.full && row.old > b.old { b.old + 1 } else { b.min };
        }
        let above = last.map_or(&[][..], |l| &above[l].cells);
        for i in 0..row.cells.len() {
            let c = &row.cells[i];
            let same = |d: &(usize, &Cell)| {
                let (j, d) = *d;
                let signs = || i == 0 || j == 0 || above[j - 1].old_end == row.cells[i - 1].old_end;
                (c.wide || d.wide) && c.kind == d.kind && !c.kind.is_empty() && !c.text.contains('\n') && !d.text.contains('\n') && (!matches!(c.kind.as_str(), "after =" | "first") || signs())
            };
            let mut join = |id: Option<usize>| {
                let id = id.unwrap_or(sizes.len());
                if id == sizes.len() {
                    sizes.push(0);
                }
                sizes[id] += 1;
                id
            };
            let left = join(above.iter().enumerate().find(|(_, d)| d.old == c.old).filter(same).map(|(_, d)| d.left));
            let right = join(above.iter().enumerate().find(|(_, d)| d.old_end == c.old_end).filter(same).map(|(_, d)| d.right));
            (row.cells[i].left, row.cells[i].right) = (left, right);
        }
        last = Some(r);
    }
    // each one follows only its biggest group
    let mut groups = 0;
    let mut ids: HashMap<usize, usize> = HashMap::new();
    for c in rows.iter_mut().flat_map(|r| &mut r.cells) {
        let mut id = |old: usize| *ids.entry(old).or_insert_with(|| (groups, groups += 1).0);
        (c.left, c.right) = match (sizes[c.left], sizes[c.right]) {
            (l, r) if r > l => (usize::MAX, id(c.right)),
            (l, _) if l > 1 => (id(c.left), usize::MAX),
            _ => (usize::MAX, usize::MAX),
        };
    }
    groups
}

fn start(rows: &[Row], brackets: &[Bracket], r: usize) -> usize {
    let row = &rows[r];
    let (Place::Inside(b) | Place::Close(b)) = row.place else {
        let Place::Block(level) = row.place else { unreachable!() };
        return level * 4;
    };
    let b = &brackets[b];
    let line = rows[b.row].cells[0].new;
    let c = &rows[b.row].cells[b.cell];
    let bracket = end(c.new, &c.text) - 1;
    match row.place {
        Place::Close(_) if b.full && row.old == b.old && row.old != rows[b.row].old => bracket,
        Place::Close(_) => line,
        _ if b.full && row.old > b.old => bracket + 1,
        _ => line + 4,
    }
}

/// Gives each thing its new column. A column depends on others: goes on until nothing moves.
fn place(rows: &mut [Row], brackets: &[Bracket], groups: usize) {
    let mut cols = vec![0; groups];
    for _ in 0..100 {
        let mut now = vec![0; groups];
        for r in 0..rows.len() {
            let mut at = start(rows, brackets, r);
            for c in &mut rows[r].cells {
                at += c.gap;
                let size = c.text.chars().count();
                if c.left != usize::MAX {
                    now[c.left] = at.max(now[c.left]);
                    at = at.max(cols[c.left]);
                } else if c.right != usize::MAX {
                    now[c.right] = (at + size).max(now[c.right]);
                    at = at.max(cols[c.right].saturating_sub(size));
                }
                c.new = at;
                at = end(at, &c.text);
            }
        }
        if now == cols {
            break;
        }
        cols = now;
    }
}

/// The new column of the comments at the end of lines: those that were in one column stay so,
/// as near to the longest line as they were.
fn place_notes(rows: &mut [Row]) -> Vec<usize> {
    let mut groups: Vec<(usize, usize)> = vec![]; // the end of the longest line, the smallest space
    let mut seen: HashMap<usize, (usize, usize)> = HashMap::new(); // old column -> row, space
    for r in 0..rows.len() {
        let (above, here) = rows.split_at_mut(r);
        let row = &mut here[0];
        let Some(note) = &mut row.note else { continue };
        if let Some(c) = row.cells.last() {
            let near = seen.get(&note.old).filter(|(l, gap)| l + 1 == r || l + 10 > r && note.gap.max(*gap) > 2);
            let id = near.map_or(groups.len(), |(l, _)| above[*l].note.as_ref().unwrap().group.unwrap());
            if id == groups.len() {
                groups.push((0, usize::MAX));
            }
            let g = &mut groups[id];
            *g = (g.0.max(end(c.new, &c.text)), g.1.min(note.gap.max(1)));
            note.group = Some(id);
            seen.insert(note.old, (r, note.gap));
        } else if !row.exact && !row.blank {
            // the rest of the comment above
            let up = above.last().and_then(|a| a.note.as_ref()).filter(|n| n.old == note.old);
            note.group = up.and_then(|n| n.group);
        }
    }
    groups.iter().map(|g| g.0 + g.1).collect()
}

/// An empty line between two functions or things. Very short functions can stay together.
fn separate(rows: &mut [Row]) {
    let edge = |r: &Row| matches!(r.place, Place::Block(0));
    let mut last: Option<usize> = None; // the function or thing just above
    for r in 0..rows.len() {
        if !edge(&rows[r]) || rows[r].cells.is_empty() {
            continue;
        }
        if !matches!(rows[r].cells[0].text.as_str(), "func" | "thing") {
            last = None;
            continue;
        }
        let mut top = r; // with the comments above it
        while top > 0 && !rows[top].blank && rows[top - 1].cells.is_empty() && edge(&rows[top - 1]) {
            top -= 1;
        }
        let size = rows[r + 1..].iter().take_while(|x| !edge(x)).count();
        if last.is_some_and(|l| size > 1 || top - l > 2) {
            rows[top].blank = true;
        }
        last = Some(r);
    }
}

fn once(text: &str) -> Res<String> {
    let src: Vec<char> = text.chars().collect();
    let (mut rows, brackets) = read(&src, &syntax::words(text)?);
    separate(&mut rows);
    let groups = line_up(&mut rows, &brackets);
    place(&mut rows, &brackets, groups);
    let notes = place_notes(&mut rows);
    let new_line = if text.split_inclusive('\n').next().is_some_and(|l| l.ends_with("\r\n")) { "\r\n" } else { "\n" };
    let mut out = String::new();
    for r in 0..rows.len() {
        let row = &rows[r];
        if row.blank {
            out += new_line;
        }
        let mut at = 0;
        for c in &row.cells {
            out.extend(std::iter::repeat_n(' ', c.new - at));
            out += &c.text;
            at = end(c.new, &c.text);
        }
        if let Some(n) = &row.note {
            let col = n.group.map_or_else(|| start(&rows, &brackets, r), |g| notes[g]);
            out.extend(std::iter::repeat_n(' ', col - at));
            out += &n.text;
        }
        out += new_line;
    }
    Ok(out)
}

/// Until nothing moves.
fn again(text: &str) -> String {
    let mut new = text.to_string();
    for _ in 0..10 {
        let Ok(next) = once(&new) else { break };
        if next == new {
            break;
        }
        new = next;
    }
    new
}
/// The tidy form of a program that is not in a file, if it can be read.
pub fn text(text: &str) -> Option<String> {
    let words = |t: &str| syntax::words(t).ok().map(|w| format!("{:?}", w.iter().map(|w| &w.0).collect::<Vec<_>>()));
    let good = words(text)?;
    let new = again(text);
    (words(&new)? == good).then_some(new)
}

/// All that counts in a program: its tree and its words, without their places.
fn meaning(path: &Path, text: &str, files: &mut syntax::Files) -> Res<String> {
    let tree = syntax::parse_alone(files, path, text)?;
    let words: Vec<Tok> = syntax::words(text)?.into_iter().map(|w| w.0).collect();
    Ok(format!("{tree:?} {words:?}"))
}

enum Problem {
    Mistake(syntax::Files, syntax::Error),
    Other(String),
}

fn tidy(path: &Path) -> Result<(String, String), Problem> {
    let name = path.display();
    let bytes = std::fs::read(path).map_err(|e| Problem::Other(format!("can't read {name} ({e})")))?;
    let Ok(all) = String::from_utf8(bytes) else { return Err(Problem::Other(format!("{name} is not a text file (save it as UTF-8)"))) };
    let text = all.strip_prefix('\u{feff}').unwrap_or(&all); // the mark that some editors put first
    let mut files = syntax::Files::default();
    let good = match meaning(path, text, &mut files) {
        Ok(m) => m,
        Err(e) => return Err(Problem::Mistake(files, e)),
    };
    let new = again(text);
    if !meaning(path, &new, &mut syntax::Files::default()).is_ok_and(|m| m == good) {
        return Err(Problem::Other(format!("I can't tidy {name} without changing what it does, so I left it. This is a bug in Colibri")));
    }
    let new = all[..all.len() - text.len()].to_string() + &new;
    Ok((all, new))
}

/// Writes next to the file, then takes its place: the file is never half-written.
pub fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let path = path.canonicalize()?; // a link stays a link
    let rights = path.metadata()?.permissions();
    if rights.readonly() {
        return Err(std::io::Error::other("it is read-only"));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.{}", std::process::id()));
    let write = || {
        let mut f = std::fs::File::create(&temp)?;
        f.write_all(text.as_bytes())?;
        f.set_permissions(rights)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&temp, &path)
    };
    write().inspect_err(|_| drop(std::fs::remove_file(&temp)))
}

/// All the programs of a folder, but not the packages that `coli add` brought.
fn find(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut inside: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    inside.sort_by_key(|f| f.file_name());
    for f in inside {
        let name = f.file_name();
        let path = if dir == Path::new(".") { PathBuf::from(&name) } else { f.path() };
        let kind = f.file_type()?;
        if name.to_string_lossy().starts_with('.') || name == "packages" && dir.join("packages.txt").exists() {
            continue;
        } else if kind.is_dir() {
            find(&path, out)?;
        } else if kind.is_file() && path.extension().is_some_and(|e| e == "coli") {
            out.push(path);
        }
    }
    Ok(())
}

/// Returns false when there was a problem, or for `--check` when a file is not tidy.
pub fn run(places: &[String], check: bool) -> bool {
    let mut files = vec![];
    let mut good = true;
    let mut problem = |p: Problem| {
        good = false;
        match p {
            Problem::Mistake(of, e) => crate::print_error(&of, &e),
            Problem::Other(msg) => eprintln!("Error: {msg}"),
        }
    };
    for p in places.iter().map(Path::new) {
        if !p.is_dir() {
            files.push(crate::program(Some(&p.to_string_lossy()), "tidy").into());
        } else if let Err(e) = find(p, &mut files) {
            problem(Problem::Other(format!("can't read the folder {} ({e})", p.display())));
        }
    }
    let mut changed = 0;
    for f in &files {
        let name = f.display();
        match tidy(f) {
            Ok((old, new)) if old == new => {}
            Ok(_) if check => {
                println!("not tidy: {name}");
                changed += 1;
            }
            Ok((_, new)) => match replace(f, &new) {
                Ok(()) => {
                    println!("tidied {name}");
                    changed += 1;
                }
                Err(e) => problem(Problem::Other(format!("can't write {name} ({e})"))),
            },
            Err(p) => problem(p),
        }
    }
    if files.is_empty() && good {
        println!("There is no .coli file here.");
    } else if changed == 0 && good {
        println!("Everything is already tidy.");
    }
    good && !(check && changed > 0)
}
