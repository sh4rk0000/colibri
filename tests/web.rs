//! `import web`, with a small site made here that repeats what it receives.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::Command;

const PROGRAM: &str = r#"
import web
site = args()[0]
print(web.get(site + "/a b/é?x=1").lines()[0])
print(web.get(site, {"X-Key": "secret \"1\"\nX-Bad: 2"}).find("x-key: secret \"1\" X-Bad: 2") > 0)
print(web.post(site, "line 1\nline \"2\" \\ é @x").ends_with("[line 1\nline \"2\" \\ é @x]"))
print(web.post(site, "@Cargo.toml").ends_with("[@Cargo.toml]"), web.post(site, "").starts_with("POST / "))
print(web.send("DELETE", site + "/x").lines()[0], web.send("PUT", site, 12).ends_with("[12]"))
print(web.get(site + "/moved").lines()[0], web.get(site + "/empty") == "")
print(len(web.get(site + "/big")))
web.download(site + "/file", args()[1] + "/web file.txt")
print(read_file(args()[1] + "/web file.txt").lines()[0])
delete_file(args()[1] + "/web file.txt")
for page in ["/404", "/500"]
    try
        web.get(site + page)
    catch e
        print(e.replace(site, ""))
try
    web.download(site + "/404", args()[1] + "/no.txt")
catch e
    print("no download", file_exists(args()[1] + "/no.txt"))
"#;
const WANT: &str = r#"GET /a%20b/%C3%A9?x=1 HTTP/1.1
true
true
true true
DELETE /x HTTP/1.1 true
GET /there HTTP/1.1 true
3000000
GET /file HTTP/1.1
"/404" answered 404 (this page doesn't exist)
"/500" answered 500
no download false
"#;

#[test]
fn web() {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let site = format!("http://{}", door.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in door.incoming() {
            let mut c = c.unwrap();
            let mut r = BufReader::new(c.try_clone().unwrap());
            let (mut head, mut size) = (String::new(), 0);
            loop {
                let mut l = String::new();
                r.read_line(&mut l).unwrap();
                if l.trim().is_empty() {
                    break;
                }
                let low = l.to_lowercase();
                if let Some(n) = low.strip_prefix("content-length:") {
                    size = n.trim().parse().unwrap();
                }
                head += &if low.starts_with("x-") { l.replacen("X-Key", "x-key", 1) } else { l };
            }
            let mut body = vec![0; size];
            r.read_exact(&mut body).unwrap();
            let mut answer = format!("{}[{}]", head.replace('\r', ""), String::from_utf8(body).unwrap());
            let state = match head.split(' ').nth(1).unwrap() {
                "/404" => "404 Not Found",
                "/500" => "500 Oops",
                "/moved" => "302 Found\r\nLocation: /there",
                "/empty" => {
                    answer.clear();
                    "200 OK"
                }
                "/big" => {
                    answer = "0123456789".repeat(300_000);
                    "200 OK"
                }
                _ => "200 OK",
            };
            let _ = write!(c, "HTTP/1.1 {state}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
        }
    });
    let tmp = std::env::temp_dir();
    let f = tmp.join(format!("colibri-web-{}.coli", std::process::id()));
    std::fs::write(&f, PROGRAM).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg(&f).arg(site).arg(&tmp).env("NO_PROXY", "127.0.0.1").output().unwrap();
    std::fs::remove_file(f).unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap(), WANT);
}
