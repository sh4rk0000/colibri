//! A program step by step: what Blockibri gets, and that looking changes nothing.

use colibri_playground::steps;

fn ask(from: usize, count: usize, program: &str, answers: &[&str]) -> String {
    steps(&format!("0.5 1000 {from} {count} 2026-12-27 12:00:00\0{program}{}", answers.iter().map(|a| format!("\0{a}")).collect::<String>()))
}
/// The value of each `"name":` that is a number or a text.
fn all(json: &str, name: &str) -> Vec<String> {
    json.split(&format!("\"{name}\":")).skip(1).map(|t| t.trim_start_matches('"').split(['"', ',', '}']).next().unwrap().to_string()).collect()
}

const PROGRAM: &str = "func twice(n)
    r = n * 2
    return r

total = 0
for i in 1 to 3
    total += twice(i)
print(total)
name = ask(\"Who? \")
names = [name, \"Bob\"]
print(names[5])
";

#[test]
fn lines_and_values() {
    let first = ask(0, 100, PROGRAM, &[]);
    assert_eq!(all(&first, "line").join(" "), "5 6 7 2 3 6 7 2 3 6 7 2 3 6 8 9", "{first}");
    assert_eq!(all(&first, "end"), ["ask"]);
    assert!(first.contains("\"out\":\"12\\n\"") && first.contains("\"out\":\"Who? \""), "{first}");
    // in the function: its variables, and those of the main program. `r` has no value yet
    let inside = first.split("{\"line\":").nth(4).unwrap();
    assert_eq!(
        inside,
        "2,\"file\":0,\"calls\":[\"twice\"],\"out\":\"\",\"main\":[{\"name\":\"total\",\"kind\":\"number\",\"value\":\"0\",\"inside\":[]},{\"name\":\"i\",\"kind\":\"number\",\"value\":\"1\",\"inside\":[]}],\"inside\":[{\"name\":\"n\",\"kind\":\"number\",\"value\":\"1\",\"inside\":[]}]},"
    );
    let end = ask(0, 100, PROGRAM, &["Zoe"]);
    assert_eq!(all(&end, "end"), ["fail"]);
    assert!(end.contains("[[\"0\",\"\\\"Zoe\\\"\"],[\"1\",\"\\\"Bob\\\"\"]]") && end.contains("\"end\":\"fail\",\"line\":11,"), "{end}");
}
#[test]
fn a_few_at_a_time() {
    let program = "n = 0\nfor i in 1 to 40\n    n += random(1, 100)\n    print(n)\nprint(\"end\")\n";
    let whole = ask(0, 1000, program, &[]);
    let (mut parts, mut from) = (String::new(), 0);
    loop {
        let part = ask(from, 7, program, &[]);
        let n = all(&part, "line").len();
        from += n;
        let steps = &part["{\"steps\":[".len()..part.rfind("],\"out\":").unwrap()];
        parts += &(String::from(if parts.is_empty() || n == 0 { "" } else { "," }) + steps);
        if all(&part, "end") != ["more"] {
            break;
        }
    }
    assert!(whole.starts_with(&format!("{{\"steps\":[{parts}],")), "{parts}\n\n{whole}");
}
#[test]
fn a_window_that_nobody_sees() {
    let t = ask(0, 50, "import game\ngame.open(\"x\", 300, 200)\nx = 0\nwhile game.running()\n    x += game.width()\n    game.circle(x, 10, 5)\n", &[]);
    assert!(all(&t, "end") == ["more"] && t.contains("\"value\":\"600\""), "{t}");
}
