//! `coli speed`: the slow line is known, and must be found.

mod limit;

use std::path::PathBuf;
use std::process::Command;

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// Tests run at the same time: two of them with the same name must not share a folder.
fn number() -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    format!("{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}
/// What the program shows, then the report.
fn speed(name: &str, program: &str, language: &str) -> (String, String) {
    let dir = Folder(std::env::temp_dir().join(format!("colibri-speed-test-{name}-{}", number())));
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.0.join("a.coli"), program).unwrap();
    std::fs::write(dir.0.join("tools.coli"), "func work(n)\n    t = 0\n    for i in 1 to n\n        t += i * i % 7\n    return t\n").unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    let o = c.args(["speed", "a.coli"]).current_dir(&dir.0).env("COLIBRI_LANG", language).env("COLIBRI_NO_WINDOW", "30").env("COLIBRI_SPEED_CORES", "1").output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace("\r\n", "\n");
    (text(o.stdout), text(o.stderr))
}
/// The part of a line in the first table: "  line 6    81%  ..."
fn part(report: &str, place: &str) -> u32 {
    let line = report.lines().find_map(|l| l.trim_start().strip_prefix(place)?.strip_prefix(' '));
    line.and_then(|l| l.trim_start().split('%').next()?.parse().ok()).unwrap_or(0)
}

#[test]
fn the_slow_line() {
    let _limit = limit::start();
    let program = "seen = [0]
found = 0
for x in 1 to 40000
    if x * 7 in seen
        found += 1
    else
        seen.add(x * 7)
print(found)

func quick(n)
    return n + 1
print(quick(1))
";
    let (shown, report) = speed("slow", program, "en");
    assert_eq!(shown, "0\n2\n");
    assert!(part(&report, "line 4") > 70, "{report}");
    assert!(report.starts_with("\na.coli ran for ") && report.contains("  if x * 7 in seen\n"), "{report}");
    assert!(report.contains("To make it faster:\n  line 4   `seen` is a list, so `in` looks at its items one after the other."), "{report}");
    let (_, french) = speed("french", program, "fr");
    assert!(part(&french, "ligne 4") > 70 && french.contains("Pour aller plus vite :\n  ligne 4   `seen` est une liste"), "{french}");
}
#[test]
fn functions_files_and_mistakes() {
    let _limit = limit::start();
    // the work is in another file; the program ends with a mistake
    let (shown, report) = speed("files", "import tools\nprint(tools.work(200000000))\nx = [1]\nprint(x[4])\n", "en");
    assert_eq!(shown, "400000001\n");
    assert!(report.starts_with("Error on line 4: there is no item number 4"), "{report}");
    let slow = part(&report, "tools.coli, line 4") + part(&report, "tools.coli, line 3");
    assert!(slow > 90 && report.contains("%  tools.work\n") && !report.contains("faster"), "{report}");
}
#[test]
fn memory() {
    let _limit = limit::start();
    let (_, report) = speed("memory", "words = []\nfor i in 1 to 4000000\n    words.add(\"word number {i}\")\n    if i % 100000 == 0\n        words = []\nprint(len(words))\n", "en");
    let after = report.split("\nMemory: ").nth(1).unwrap_or_else(|| panic!("{report}"));
    assert!(part(after, "line 3") > 90 && !after.contains("cleaned 0 times"), "{report}");
    let made: u32 = after.split(' ').next().unwrap().parse().unwrap();
    assert!((250..600).contains(&made), "{report}"); // 4 million texts of 64 to 80 bytes, and the lists
}
#[test]
fn several_cores() {
    let _limit = limit::start();
    let program = "func heavy(n)\n    t = 0.0\n    for i in 1 to 200000\n        t += sqrt(i * n)\n    return t\nprint(sum(parallel [heavy(i) for i in 1 to 2000]) > 0)\n";
    let (shown, report) = speed("cores", program, "en");
    assert_eq!(shown, "true\n");
    assert!(part(&report, "line 4") + part(&report, "line 3") > 80, "{report}");
}
#[test]
fn images() {
    let _limit = limit::start();
    let program = "import game
game.open(\"x\", 300, 200)
n = 0
x = 1
while game.running()
    n += 1
    game.clear(\"black\")
    if n == 20
        for i in 1 to 100000000
            x += i * x % 7
print(x > 0)
";
    let (_, report) = speed("images", program, "en");
    assert!(report.contains("\nImages: 30, with ") && report.contains("  image 20: "), "{report}");
    let line = report.lines().find(|l| l.contains("image 20: ")).unwrap();
    assert!(line.ends_with(", most of it on line 10") || line.ends_with(", most of it on line 9"), "{report}");
}
/// The drawings wait in a list until the end of the image: the time of the image has all of them.
#[test]
fn drawings() {
    let _limit = limit::start();
    let program = "import game\ngame.open(\"x\", 1200, 900)\nwhile game.running()\n    for i in 1 to 300\n        game.circle(600, 450, 440, \"#ff000080\")\n";
    let (_, report) = speed("drawings", program, "en");
    assert!(part(&report, "line 3") > 50 && report.contains("on the line with running()"), "{report}");
    let work: f64 = report.split("\nImages: 30, with ").nth(1).unwrap_or_else(|| panic!("{report}")).split(' ').next().unwrap().parse().unwrap();
    assert!(work > 5.0, "{report}");
}
/// Every module: their C code has everything that a compiler can meet.
#[test]
fn the_modules() {
    let _limit = limit::start();
    let program = "import web\nimport net\nimport store\nimport ui\nsite = web.serve_https(0)\nserver = net.server(0)\nkept = store.open(\"kept\")\nui.open(\"é\", 300, 200)\nprint(\"fine\")\n";
    let (shown, report) = speed("modules", program, "en");
    assert_eq!(shown, "fine\n", "{report}");
}
#[test]
fn nothing_to_say() {
    let _limit = limit::start();
    let (shown, report) = speed("tiny", "print(1)\n", "en");
    assert!(shown == "1\n" && report.contains("worked too little to say where its time goes."), "{report}");
}
#[cfg(unix)]
#[test]
fn a_program_that_is_stopped_still_says_it() {
    let _limit = limit::start();
    use std::os::unix::process::CommandExt;
    let dir = Folder(std::env::temp_dir().join(format!("colibri-speed-test-stop-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(dir.0.join("a.coli"), "print(\"go\")\nn = 1\nwhile true\n    n = (n * 7 + 3) % 1000003 + 1\n    if n == 1000004\n        print(n)\n").unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
    let mut p = c.args(["speed", "a.coli"]).current_dir(&dir.0).env("COLIBRI_LANG", "en").env("COLIBRI_LIVE", "1").process_group(0).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    // on a busy computer, it can take long to compile
    std::io::Read::read_exact(p.stdout.as_mut().unwrap(), &mut [0; 3]).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(1));
    // like Ctrl+C, that everybody in the terminal gets. (INT itself is ignored under a shell script with &)
    assert!(Command::new("kill").args(["-TERM", "--", &format!("-{}", p.id())]).status().unwrap().success());
    let report = String::from_utf8(p.wait_with_output().unwrap().stderr).unwrap();
    assert!(["line 3", "line 4", "line 5"].iter().map(|l| part(&report, l)).sum::<u32>() > 90, "{report}");
}
