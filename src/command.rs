//! What a person types after `coli`: the help, the file that a command needs, `coli new`,
//! `coli update` and `coli uninstall`.

use crate::check::closest;
use crate::stop;
use std::path::Path;

pub const HELP: &str = "\
Colibri, the small fast language for servers, tools and apps

  coli new hello            start a new program
  coli run app.coli         run a program
  coli watch app.coli       the same, and it starts again each time that you save
  coli step app.coli        run it line by line, and see its variables
  coli speed app.coli       run it, then see which lines take the time
  coli check app.coli       look for mistakes without running
  coli tidy app.coli        put its spaces and empty lines in order (or a whole folder)
  coli build app.coli       make the programs for Windows, Linux and Mac
  coli build --web app.coli  make a web page that runs it
  coli blocks               Blockibri: make a program by moving blocks, in your browser

  coli find csv             look for a package, official or made by others
  coli add table            get a package, then write `import table`
  coli add user/project     the same, from github.com/user/project
  coli add                  get again all those of packages.txt
  coli remove table

Options:
  coli build --windows --linux --mac    only these systems
  coli build -o name                    name of the program
  coli build --web --with levels        also put this file or folder in the page
  coli tidy --check                     only say which files are not tidy
  coli blocks --no-browser              only show the address of the page

Other:
  coli version    coli update    coli uninstall

The guide: https://github.com/sh4rk0000/colibri/blob/main/GUIDE.md
";
const COMMANDS: &[&str] = &["new", "run", "watch", "step", "speed", "blocks", "check", "tidy", "build", "find", "add", "remove", "help", "version", "update", "uninstall"];

fn hint(msg: String, hint: String) -> ! {
    stop(&format!("Error: {msg}\nHint: {hint}"))
}

fn quoted(file: impl std::fmt::Display) -> String {
    let s = file.to_string();
    if s.contains(' ') { format!("\"{s}\"") } else { s }
}

/// The programs of a folder, by name.
fn programs(dir: &Path) -> Vec<String> {
    let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    let names = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned());
    let mut v: Vec<String> = names.filter(|n| n.ends_with(".coli") && !n.starts_with('.')).collect();
    v.sort();
    v
}

/// The file that `coli cmd` needs. Explains what is wrong when it can't be a program.
pub fn program(file: Option<&str>, cmd: &str) -> String {
    let Some(file) = file else {
        let here = programs(Path::new("."));
        match here.first() {
            Some(f) => hint("which file?".into(), format!("coli {cmd} {}", quoted(f))),
            None => hint("which file?".into(), format!("coli {cmd} app.coli   (no program yet? coli new app)")),
        }
    };
    let path = Path::new(file);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if path.is_dir() {
        let inside = programs(path);
        let same = inside.iter().find(|p| **p == format!("{name}.coli")).or(inside.first());
        match same {
            Some(p) => hint(format!("{file} is a folder, not a program"), format!("coli {cmd} {}", quoted(path.join(p).display()))),
            None => hint(format!("{file} is a folder, not a program"), "give the name of a file that ends with .coli".into()),
        }
    }
    if file.ends_with(".coli") && path.exists() {
        return file.into();
    }
    if name.ends_with(".coli.txt") && path.exists() {
        // what Windows does with Notepad, without showing it
        hint(format!("{file} ends with .txt"), format!("rename it {}", name.trim_end_matches(".txt")));
    }
    let with = if file.ends_with(".coli") { file.to_string() } else { format!("{file}.coli") };
    if with != file && Path::new(&with).is_file() {
        hint(format!("{file} doesn't end with .coli"), format!("coli {cmd} {}", quoted(with)));
    }
    if path.exists() {
        hint(format!("{file} is not a Colibri program"), "the name of a program ends with .coli".into());
    }
    let msg = format!("the file {file} doesn't exist");
    if Path::new(&format!("{with}.txt")).is_file() {
        hint(msg, format!("its name is {name}.txt: remove the .txt at the end", name = Path::new(&with).file_name().unwrap().to_string_lossy()));
    }
    let dir = path.parent().unwrap_or(Path::new(""));
    let there = programs(dir);
    let wanted = Path::new(&with).file_name().unwrap_or_default().to_string_lossy();
    if let Some(p) = closest(wanted.trim_end_matches(".coli"), there.iter().map(|p| p.trim_end_matches(".coli"))) {
        hint(msg, format!("did you mean {}?", dir.join(format!("{p}.coli")).display()));
    }
    match there.len() {
        0 => hint(msg, "go to the folder of your program first: cd folder".into()),
        n => hint(msg, format!("there is {}{}", there[..n.min(5)].join(", "), if n > 5 { "..." } else { "" })),
    }
}

/// `coli word`, when it is not a command.
pub fn unknown(word: &str) -> ! {
    if Path::new(word).exists() || Path::new(&format!("{word}.coli")).exists() || word.contains(['.', '/', '\\']) {
        program(Some(word), "run");
    }
    match closest(word, COMMANDS.iter().copied()) {
        Some(c) => hint(format!("I don't know the command {word}"), format!("did you mean coli {c}?")),
        None => hint(format!("I don't know the command {word}"), "coli help shows them all".into()),
    }
}

/// A folder with a first program, small enough to understand everything.
pub fn new(name: Option<&String>) {
    let Some(name) = name else { hint("which name?".into(), "coli new hello".into()) };
    let name = name.trim_end_matches(".coli");
    if name.is_empty() || name.starts_with(['-', ' ']) || name.ends_with(' ') || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')) {
        hint(format!("`{name}` can't be the name of a program"), "use letters, digits, - and _, for example: coli new hello".into());
    }
    if Path::new(name).exists() {
        hint(format!("{name} already exists here"), "choose another name".into());
    }
    let file = Path::new(name).join(format!("{name}.coli"));
    let run = format!("coli run {}", quoted(format!("{name}.coli")));
    let text = format!(
        "# Your first program. To start it: {run}
name = ask(\"What is your name? \")
print(\"Hello {{name}}!\")

# A list, and a loop
for color_name in [\"red\", \"yellow\", \"green\"]
    print(color(\"Colibri\", color_name))

# Now change something, and run it again
"
    );
    let made = std::fs::create_dir(name).and_then(|_| std::fs::write(&file, crate::language::lines(&text)));
    if let Err(e) = made {
        stop(&format!("Error: can't make {} ({e})", file.display()));
    }
    println!("made {}\n\nTo start it:\n  cd {}\n  {run}", file.display(), quoted(name));
}

const PLACE: &str = "https://raw.githubusercontent.com/sh4rk0000/colibri/main";

/// `coli update` and `coli uninstall`: the installer does both.
pub fn installer(what: &str) -> ! {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let ours = Path::new(&home).join(".colibri").canonicalize();
    let exe = std::env::current_exe().and_then(|e| e.canonicalize());
    let mine = matches!((&ours, &exe), (Ok(o), Ok(e)) if e.starts_with(o));
    let line = if cfg!(windows) { format!("irm {PLACE}/install.ps1 | iex") } else { format!("curl -fsSL {PLACE}/install.sh | sh") };
    if !mine {
        let where_ = exe.map(|e| e.display().to_string()).unwrap_or_default();
        hint(format!("this coli ({where_}) was not put there by the installer"), format!("to install Colibri: {line}"));
    }
    #[cfg(windows)]
    {
        let again = format!("& ([scriptblock]::Create((irm {PLACE}/install.ps1))) uninstall");
        stop(&format!("Windows can't change a program that is running. Copy this line in PowerShell:\n  {}", if what == "update" { line } else { again }))
    }
    #[cfg(not(windows))]
    match std::process::Command::new("sh").args(["-c", include_str!("../install.sh"), "colibri", what]).status() {
        Ok(s) => std::process::exit(s.code().unwrap_or(1)),
        Err(e) => stop(&format!("Error: can't start sh ({e})")),
    }
}
