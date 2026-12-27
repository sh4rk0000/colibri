//! Blockibri: the blocks of a program must give back the same program.

use colibri_playground::syntax::{parse_alone, words, Files};
use colibri_playground::tree::{nodes, parse, read, text, write, Node};
use std::path::{Path, PathBuf};

fn programs(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()) {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        if f.is_dir() && !name.starts_with('.') && !["target", "dist", "node_modules"].contains(&name.as_str()) {
            programs(&f, out);
        } else if name.ends_with(".coli") {
            out.push((f.clone(), std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n")));
        }
    }
}
/// All the programs of the repository, and those inside the guides.
fn all() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut v = vec![];
    programs(&root, &mut v);
    for guide in ["GUIDE.md", "GUIDE.fr.md"] {
        let t = std::fs::read_to_string(root.join(guide)).unwrap().replace("\r\n", "\n");
        for (i, part) in t.split("```python").skip(1).enumerate() {
            let code = part.split("```").next().unwrap().split_once('\n').unwrap().1;
            v.push((format!("{guide}, program {}", i + 1).into(), code.into()));
        }
    }
    v.retain(|(p, t)| parse_alone(&mut Files::default(), p, t).is_ok());
    assert!(v.len() > 100, "{}", v.len());
    v
}

/// Without the numbers that the parser gives to the values: a comparison like 1 < x < 5 uses some.
fn tree(t: &str) -> String {
    let all = format!("{:?}", parse_alone(&mut Files::default(), Path::new("a.coli"), t).unwrap_or_else(|e| panic!("line {}: {}\n{t}", e.line, e.msg)));
    let mut out = String::new();
    for (i, part) in all.split("id: ").enumerate() {
        out += if i > 0 { part.trim_start_matches(|c: char| c.is_ascii_digit()) } else { part };
    }
    let names = |t: &str| t.split("\", ").map(|p| p.trim_start_matches(|c: char| c.is_ascii_digit()).to_string()).collect::<Vec<_>>().join("\", ");
    names(&out)
}
/// The comments of a program, in any order.
fn comments(t: &str) -> Vec<String> {
    let src: Vec<char> = t.chars().collect();
    let (mut out, mut pos) = (vec![], 0);
    for (_, from, to) in words(t).unwrap() {
        if from > pos {
            let between: String = src[pos..from].iter().collect();
            out.extend(between.lines().filter_map(|l| l.find('#').map(|i| l[i..].trim_end().to_string())));
        }
        pos = pos.max(to);
    }
    out.sort();
    out
}
fn forget(list: &mut [Node]) {
    for n in list {
        n.src.clear();
        forget(&mut n.body);
        forget(&mut n.next);
    }
}

#[test]
fn untouched_programs_stay_the_same() {
    for (p, t) in all() {
        let back = text(&nodes(&t).unwrap()).0;
        assert!(tree(&t) == tree(&back) && comments(&t) == comments(&back), "{}\n{back}", p.display());
        if colibri_playground::tidy_text(&t).as_deref() == Some(&t) {
            let line = t.lines().zip(back.lines()).position(|(a, b)| a != b);
            let show = |t: &str| t.lines().skip(line.unwrap_or(0).saturating_sub(2)).take(5).collect::<Vec<_>>().join("\n");
            assert!(t == back, "{}, line {line:?}\n{}\n--- became\n{}", p.display(), show(&t), show(&back));
        }
    }
}

#[test]
fn rewritten_programs_mean_the_same() {
    for (p, t) in all() {
        let mut n = nodes(&t).unwrap();
        forget(&mut n);
        let back = text(&n).0;
        if tree(&t) != tree(&back) {
            let (a, b) = (tree(&t), tree(&back));
            let i = a.bytes().zip(b.bytes()).position(|(a, b)| a != b).unwrap_or(0);
            let cut = |s: &str| s.chars().skip(i.saturating_sub(200)).take(400).collect::<String>();
            panic!("{}\n{}\n---\n{}\n{back}", p.display(), cut(&a), cut(&b));
        }
        assert_eq!(comments(&t), comments(&back), "{}", p.display());
        assert_eq!(colibri_playground::tidy_text(&back).as_deref(), Some(&back[..]), "{}", p.display());
        // and once more: nothing moves any more
        assert_eq!(text(&nodes(&back).unwrap()).0, back, "{}", p.display());
    }
}

#[test]
fn json_keeps_everything() {
    for (p, t) in all() {
        assert_eq!(parse(&read(&t).unwrap()).unwrap(), nodes(&t).unwrap(), "{}", p.display());
    }
    let odd = "x = \"\\e[1m \\0 é 🐦 \\\\ \\\"\"\n";
    assert_eq!(parse(&read(odd).unwrap()).unwrap(), nodes(odd).unwrap());
    assert_eq!(parse(r#"[{"kind":"text","text":"\ud83d\udc26\/\u0041"}]"#).unwrap()[0].text, "🐦/A");
    for wrong in ["", "[", "[{]", "[{\"kind\":}]", "[] x", "[{\"kind\":\"a\",\"at\":-1}]", "[{\"nothing\":1}]", "[{\"kind\":\"\\ud83d", "[{\"kind\":\"\\u12"] {
        assert!(parse(wrong).is_err(), "{wrong}");
    }
    assert!(parse(&"[{\"args\":".repeat(100_000)).is_err());
}

#[test]
fn blocks_become_tidy_lines() {
    let make = |json: &str| {
        let all = write(json).unwrap();
        all.replace("\\n", "\n")
    };
    // a block with nothing inside still runs, and comes back empty
    let empty = "repeat 10\n    pass\n";
    let json = r#"[{"id":7,"kind":"repeat","args":[{"kind":"number","text":"10"}]}]"#;
    assert_eq!(make(json), format!("{{\"text\":\"{empty}\",\"lines\":[[7,1]]}}"));
    assert!(nodes(empty).unwrap()[0].body.is_empty());
    for t in ["try\n    x = 1\ncatch: pass\n", "match x\n    1, 2: pass\n    3 to 5\n        pass\n    else: pass\n", "if a\n    pass  # later\n", "if a: x = 1\n# below\ny = 2\n"] {
        assert_eq!(text(&nodes(t).unwrap()).0, t);
    }
    // a match without a value would be a mistake
    assert!(make(r#"[{"id":1,"kind":"match","args":[{"kind":"name","text":"x"}],"next":[{"id":2,"kind":"else"}]}]"#).starts_with("{\"text\":\"match x\n    0: pass\n    else\n        pass\n\""));
    // the lines follow the empty lines that tidy adds
    let two = r#"[{"id":1,"kind":"func","text":"a","body":[{"id":2,"kind":"break"},{"id":3,"kind":"break"}]},{"id":4,"kind":"func","text":"b","body":[{"id":5,"kind":"break"},{"id":6,"kind":"break"}]}]"#;
    assert!(make(two).ends_with("[[1,1],[2,2],[3,3],[4,5],[5,6],[6,7]]}"), "{}", make(two));
    // ( ) only where they count
    for line in ["x = (1 + 2) * 3", "x = 1 + 2 * 3", "x = 1 - (2 - 3)", "x = (-2) ** 2", "x = -2 ** 2", "x = 2 ** 3 ** 2", "x = (2 ** 3) ** 2", "x = not (a and b)", "x = (1 if a else 2) + 3", "x = (1 to 3)[0]", "x = [1 to 3 for i in 1 to 2]", "x = a not in b", "x = not a in b", "x = 0 < a <= 10", "x = (0 < a) == b", "x = - -5", "x = (a or b) and c", "x = l[0](1)", "x = (f)(1)", "x = (p.hit)()", "x = (a if b else c)(1, k = 2)", "x = pick(l)()", "x = [f, p.hit]"] {
        let t = format!("{line}\n");
        let mut n = nodes(&t).unwrap();
        forget(&mut n);
        assert_eq!(text(&n).0.replace("--", "- -"), t);
    }
}
