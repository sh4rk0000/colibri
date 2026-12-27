//! `import web`, with a small site made here that repeats what it receives.

mod limit;

use std::io::{BufRead, BufReader, Read, Write};
use std::process::Command;

const PROGRAM: &str = r#"
import web
site = args()[0]
print(web.get(site + "/a b/é?x=1").lines()[0])
print(web.get(site, {"X-Key": "secret \"1\"\nX-Bad: 2"}).find("x-key: secret \"1\" X-Bad: 2") > 0)
print(web.post(site, "line 1\nline \"2\" \\ é @x").ends_with("[line 1\nline \"2\" \\ é @x]"))
print(web.get(site, {"X-Key": "1\r\0X-Bad: 2"}).find("x-key: 1  X-Bad: 2") > 0)
try
    web.post(site, "\0" + args()[1] + "/no.txt")   # these are only data
catch e
    print(e, file_exists(args()[1] + "/no.txt"))
print(web.get(site, {"X-Key": ""}).find("x-key:") > 0)
for method in ["GET / HTTP/1.1\r\nX-Bad: 1\r\n\r\nGET", "G\0", ""]
    try
        web.send(method, site)
        print("??")
    catch e
        print("is not a method" in e)
try
    web.get(site, {"@Cargo.toml": "x"})
catch e
    print(e)
web.download(site + "/file", "-")
print(read_file("-").lines()[0])
delete_file("-")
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
true
this data has a letter number 0, it can't be sent false
true
true
true
true
"@Cargo.toml" can't be the name of a header (use letters, digits and -)
GET /file HTTP/1.1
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
    let _limit = limit::start();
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

// ---------------------------------------------------------------- web.serve

const SITE: &str = r#"
import web
site = web.serve(0)
site.files(args()[0])
site.files(args()[0], "img")
print(site.port)
repeat
    page = site.next()
    try
        if page.path == "/echo"
            page.text("{page.method}|{page.path}|{page.query}|{page.get("a", "none")}|{page.all("b")}|{page.header("X-One")}|{page.cookie("c d", "none")}|{len(page.body)}|{page.host}")
        elif page.path == "/body"
            page.text(page.body)
        elif page.path == "/json"
            page.json({"é": [1, 2]}, 201)
        elif page.path == "/more"
            page.set_cookie("c d", "x;\r\nSet-Cookie: bad=1", 1)
            page.set_cookie("old", "")
            page.set_header("X-Mine", "one\r\nX-Bad: two\0")
            page.redirect("/é b\r\nX-Bad: 3")
        elif page.path == "/big"
            page.answer("0123456789" * 500000)
        elif page.path == "/twice"
            page.answer("one")
            page.answer("two")
        elif page.path == "/ours"
            page.set_header("Content-Length", "3")
        elif page.path == "/name"
            page.set_header("a b", "3")
        elif page.path == "/status"
            page.answer("x", 99)
        elif page.path == "/empty"
            page.answer("not sent", 204)
        elif page.path == "/quit"
            page.answer("0123456789" * 500000)
            break
    catch e
        print(e)
print(site.next(0.05).path == "", web.escape("<a href='x'>\"&\"</a>"))
site.close()
try
    site.next()
catch e
    print(e)
"#;

type Out = std::process::ChildStdout;
fn site(name: &str) -> (std::process::Child, u16, BufReader<Out>, std::path::PathBuf) {
    start(name, SITE)
}
fn start(name: &str, program: &str) -> (std::process::Child, u16, BufReader<Out>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("colibri-site-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("public/sub/.git")).unwrap();
    for (f, t) in [("secret.txt", "secret"), ("public/cat.txt", "I am a cat"), ("public/sub/index.html", "<p>sub"), ("public/.env", "secret"), ("public/sub/.git/config", "secret"), ("public/é b.txt", "accents"), ("public/none", "")] {
        std::fs::write(dir.join(f), t).unwrap();
    }
    std::fs::write(dir.join("public/film.mp4"), vec![7u8; 3_000_000]).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("secret.txt"), dir.join("public/link.txt")).unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("public/up")).unwrap();
    }
    let f = dir.join("site.coli");
    std::fs::write(&f, program).unwrap();
    std::fs::create_dir(dir.join("temp")).unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_coli"));
    p.arg("run").arg(&f).arg(dir.join("public")).current_dir(&dir).env("COLIBRI_LANG", "en");
    p.env("TMPDIR", dir.join("temp")).env("TMP", dir.join("temp")).env("TEMP", dir.join("temp"));
    let mut p = p.stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut out = BufReader::new(p.stdout.take().unwrap());
    let mut port = String::new();
    out.read_line(&mut port).unwrap();
    (p, port.trim().parse().expect("the site starts"), out, dir)
}
fn call(port: u16) -> std::net::TcpStream {
    // a Mac refuses some when more than 128 come before the site has looked at the first ones
    // and one that is already closed takes no settings
    let timeout = Some(std::time::Duration::from_secs(20));
    let ready = |c: std::net::TcpStream| c.set_read_timeout(timeout).map(|_| c);
    let one = |_| std::net::TcpStream::connect(("127.0.0.1", port)).and_then(ready).map_err(|_| std::thread::sleep(std::time::Duration::from_millis(50)));
    (0..40).find_map(|i| one(i).ok()).expect("the site answers")
}
/// One answer: its first line, its other lines, what follows.
fn answer(r: &mut impl BufRead, no_body: bool) -> (String, String, Vec<u8>) {
    let (mut first, mut head, mut size) = (String::new(), String::new(), 0);
    r.read_line(&mut first).unwrap();
    loop {
        let mut l = String::new();
        if r.read_line(&mut l).unwrap() == 0 || l == "\r\n" {
            break;
        }
        if let Some(n) = l.strip_prefix("Content-Length: ") {
            size = n.trim().parse().unwrap();
        }
        head += &l;
    }
    let mut body = vec![0; if no_body { 0 } else { size }];
    r.read_exact(&mut body).unwrap();
    (first.trim().to_string(), head, body)
}
fn raw(port: u16, request: &[u8]) -> (String, String, String) {
    let mut c = call(port);
    let _ = c.write_all(request); // a refusal can come before the end
    let (a, b, d) = answer(&mut BufReader::new(c), request.starts_with(b"HEAD"));
    (a, b, String::from_utf8_lossy(&d).into_owned())
}
fn get(port: u16, path: &str) -> (String, String, String) {
    raw(port, format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
}

#[test]
fn a_site() {
    let _limit = limit::start();
    let (mut p, port, mut out, dir) = site("one");
    let echo = "GET /echo?a=%C3%A9+%26&b=1&b=&%62=2 HTTP/1.1\r\nHost: 127.0.0.1:80\r\nX-One: 1\r\nx-one:  2 \r\nCookie: z=1; c%20d=v%3B1\r\n\r\n";
    let said = "GET|/echo|a=%C3%A9+%26&b=1&b=&%62=2|é &|[\"1\", \"\", \"2\"]|1, 2|v;1|0|127.0.0.1";
    assert_eq!(raw(port, echo.as_bytes()).2, said);
    assert_eq!(raw(port, echo.replace("\r\n", "\n").as_bytes()).2, said);
    let form = "POST /echo?a=1&b=3 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/x-www-form-urlencoded; charset=UTF-8\r\nContent-Length: 13\r\n\r\na=%zz%00&b=x+";
    assert_eq!(raw(port, form.as_bytes()).2, "POST|/echo|a=1&b=3|%zz\u{fffd}|[\"x \", \"3\"]||none|13|127.0.0.1");
    assert_eq!(raw(port, form.replace("application/x-www", "text/x-www").as_bytes()).2, "POST|/echo|a=1&b=3|1|[\"3\"]||none|13|127.0.0.1");

    let (first, head, body) = get(port, "/json");
    assert!(first == "HTTP/1.1 201 Created" && head.contains("Content-Type: application/json\r\n") && body == "{\"é\": [1, 2]}", "{first} {head} {body}");
    let (first, head, _) = get(port, "/more");
    assert_eq!(first, "HTTP/1.1 303 See Other");
    for l in ["Set-Cookie: c%20d=x%3B%0D%0ASet-Cookie%3A%20bad%3D1; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400", "Set-Cookie: old=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0", "X-Mine: one  X-Bad: two ", "Location: /%C3%A9%20b%0D%0AX-Bad:%203"] {
        assert!(head.contains(&format!("{l}\r\n")), "{l}\n{head}");
    }
    assert!(!head.contains("\nX-Bad"));
    assert_eq!(get(port, "/unknown").0, "HTTP/1.1 404 Not Found");
    assert_eq!(get(port, "/empty").0, "HTTP/1.1 204 No Content");

    // several requests at once on one connection, then HEAD, which has no body
    let mut c = call(port);
    c.write_all(format!("{echo}{form}HEAD /big HTTP/1.1\r\nHost: localhost\r\n\r\n{echo}").as_bytes()).unwrap();
    let mut r = BufReader::new(c.try_clone().unwrap());
    assert_eq!(answer(&mut r, false).2, said.as_bytes());
    assert!(answer(&mut r, false).2.starts_with(b"POST|"));
    assert!(answer(&mut r, true).1.contains("Content-Length: 5000000\r\n"));
    assert_eq!(answer(&mut r, false).2, said.as_bytes());
    // the connection goes away when somebody asks for it
    c.write_all(b"GET /echo HTTP/1.1\r\nHost: localhost\r\nConnection: Close\r\n\r\n").unwrap();
    assert!(answer(&mut r, false).1.contains("Connection: close\r\n"));
    assert_eq!(r.read(&mut [0; 9]).unwrap(), 0);
    let mut c = call(port);
    c.write_all(b"GET /echo HTTP/1.0\r\n\r\n").unwrap();
    let mut all = String::new();
    c.read_to_string(&mut all).unwrap();
    assert!(all.ends_with("127.0.0.1"));

    // big things, in both directions
    let data: Vec<u8> = (0..9_000_000u32).map(|i| b'a' + (i % 23) as u8).collect();
    let mut c = call(port);
    let mut r = BufReader::new(c.try_clone().unwrap());
    write!(c, "POST /body HTTP/1.1\r\nHost: localhost\r\nExpect: 100-continue\r\nContent-Length: {}\r\n\r\n", data.len()).unwrap();
    assert_eq!(answer(&mut r, false).0, "HTTP/1.1 100 Continue");
    c.write_all(&data).unwrap();
    assert!(answer(&mut r, false).2 == data);

    // in pieces, without its size, and another request just after
    c.write_all(b"POST /body HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: Chunked\r\n\r\n4;x=\"1\"\r\nab\r\n\r\nA\r\n0123456789\r\n000\r\nX-End: 1\r\n\r\n").unwrap();
    c.write_all(echo.as_bytes()).unwrap();
    assert_eq!(answer(&mut r, false).2, b"ab\r\n0123456789");
    assert_eq!(answer(&mut r, false).2, said.as_bytes());
    write!(c, "POST /body HTTP/1.1\r\nHost: localhost\r\nExpect: 100-continue\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
    assert_eq!(answer(&mut r, false).0, "HTTP/1.1 100 Continue");
    for part in data.chunks(100_000) {
        write!(c, "{:x}\r\n", part.len()).unwrap();
        c.write_all(part).unwrap();
        c.write_all(b"\r\n").unwrap();
    }
    c.write_all(b"0\r\n\r\n").unwrap();
    assert!(answer(&mut r, false).2 == data);

    // files
    let (first, head, body) = get(port, "/cat.txt");
    assert!(first.ends_with("200 OK") && body == "I am a cat" && head.contains("Content-Type: text/plain; charset=utf-8\r\n"), "{first} {head} {body}");
    let tag = head.lines().find_map(|l| l.strip_prefix("ETag: ")).unwrap();
    let part = |more: &str| {
        let (a, b, c) = raw(port, format!("GET /img/cat.txt HTTP/1.1\r\nHost: localhost\r\n{more}\r\n\r\n").as_bytes());
        (a[9..12].to_string(), b.lines().find_map(|l| l.strip_prefix("Content-Range: ")).unwrap_or("").to_string(), c)
    };
    let want = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(part(&format!("If-None-Match: {tag}")), want("304", "", ""));
    assert_eq!(part("Range: bytes=2-3"), want("206", "bytes 2-3/10", "am"));
    assert_eq!(part("Range: bytes=7-"), want("206", "bytes 7-9/10", "cat"));
    assert_eq!(part("Range: bytes=-3"), want("206", "bytes 7-9/10", "cat"));
    assert_eq!(part("Range: bytes=5-99999999999"), want("206", "bytes 5-9/10", "a cat"));
    assert_eq!(part("Range: bytes=10-"), want("416", "bytes */10", ""));
    for odd in ["Range: bytes=3-2", "Range: bytes=-", "Range: bytes=99999999999999999999-", "Range: lines=1-2", "Range: bytes=1-2,4-5", "Range: bytes=1-2\r\nIf-Range: \"old\""] {
        assert_eq!(part(odd), want("200", "", "I am a cat"), "{odd}");
    }
    assert_eq!(get(port, "/none").2, "");
    assert!(get(port, "/film.mp4").2.len() == 3_000_000);
    assert_eq!(get(port, "/%C3%A9%20b.txt").2, "accents");
    assert_eq!(get(port, "/sub/").2, "<p>sub");
    assert!(get(port, "/sub").1.contains("Location: /sub/\r\n"));
    let bad = ["/../secret.txt", "/%2e%2e/secret.txt", "/%2e%2e%2fsecret.txt", "/..%5csecret.txt", "/sub/..%2f..%2fsecret.txt", "/.%2e/secret.txt", "/.env", "/%2eenv", "/sub/.git/config", "/link.txt", "/up/secret.txt", "//secret.txt", "/img/../../secret.txt", "/img//cat.txt", "/./cat.txt", "/cat.txt%00.html", "/cat.txt%00", "/cat.txt.", "/cat.txt%20", "/cat.txt::$DATA", "/C:/Windows/win.ini", "/C:%5cWindows%5cwin.ini", "/nul", "/CON", "/com1.txt", "/aux.html", "/lpt%C2%B9", "/%5c%5clocalhost%5cc$%5cWindows%5cwin.ini", "/%ff%fe", "/cat.txt/", "/sub/%2findex.html"];
    for b in bad {
        let (first, _, body) = get(port, b);
        assert!((first.contains(" 404 ") || first.contains(" 400 ")) && !body.contains("secret"), "{b}: {first} {body}");
    }

    assert_eq!(get(port, "/quit").2.len(), 5_000_000); // sent to the end, although the program had nothing else to do
    let mut rest = String::new();
    out.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "true &lt;a href=&#39;x&#39;&gt;&quot;&amp;&quot;&lt;/a&gt;\nthis site was closed\n");
    assert!(p.wait().unwrap().success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_site_with_bad_visitors() {
    let _limit = limit::start();
    let (mut p, port, mut out, dir) = site("bad");
    let long = "a".repeat(20_000);
    let h = "Host: localhost\r\n";
    let chunks = format!("POST /body HTTP/1.1\r\n{h}Transfer-Encoding: chunked\r\n\r\n");
    let broken: &[(&str, String)] = &[
        ("400", "hello\r\n\r\n".into()),
        ("400", "\r\n\r\n\0\u{1}\r\n\r\n".into()),
        ("400", format!("GET / HTTP/1.1 x\r\n{h}\r\n")),
        ("400", format!("GET  / HTTP/1.1\r\n{h}\r\n")),
        ("400", format!("G(T / HTTP/1.1\r\n{h}\r\n")),
        ("400", format!("GET x HTTP/1.1\r\n{h}\r\n")),
        ("400", format!("GET /a%2 HTTP/1.1\r\n{h}\r\n")),
        ("400", format!("GET /%0a HTTP/1.1\r\n{h}\r\n")),
        ("400", format!("GET /\t HTTP/1.1\r\n{h}\r\n")),
        ("505", format!("GET / HTTP/3.0\r\n{h}\r\n")),
        ("505", "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".into()),
        ("400", "GET / HTTP/1.1\r\n\r\n".into()),
        ("400", format!("GET / HTTP/1.1\r\n{h}{h}\r\n")),
        ("400", format!("GET / HTTP/1.1\r\n{h}no colon\r\n\r\n")),
        ("400", format!("GET / HTTP/1.1\r\n{h}X : 1\r\n\r\n")),
        ("400", format!("GET / HTTP/1.1\r\n{h}X: 1\r\n folded\r\n\r\n")),
        ("400", format!("GET / HTTP/1.1\r\n{h}X: a\rb\r\n\r\n")),
        ("400", format!("GET / HTTP/1.1\r\n{h}X: a\0b\r\n\r\n")),
        ("400", format!("POST / HTTP/1.1\r\n{h}Content-Length: -1\r\n\r\n")),
        ("400", format!("POST / HTTP/1.1\r\n{h}Content-Length: 1e3\r\n\r\n")),
        ("400", format!("POST / HTTP/1.1\r\n{h}Content-Length:\r\n\r\n")),
        ("400", format!("POST / HTTP/1.1\r\n{h}Content-Length: 1\r\nContent-Length: 2\r\n\r\nab")),
        ("400", format!("POST / HTTP/1.1\r\n{h}Transfer-Encoding: chunked\r\nContent-Length: 5\r\n\r\n0\r\n\r\n")),
        ("400", format!("POST / HTTP/1.1\r\n{h}Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n")),
        ("400", "POST / HTTP/1.0\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n".into()),
        ("501", format!("POST / HTTP/1.1\r\n{h}Transfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n")),
        ("400", format!("{chunks}x\r\n")),
        ("400", format!("{chunks}\r\n")),
        ("400", format!("{chunks} 5\r\nhello\r\n0\r\n\r\n")),
        ("400", format!("{chunks}-5\r\nhello\r\n0\r\n\r\n")),
        ("400", format!("{chunks}0x5\r\nhello\r\n0\r\n\r\n")),
        ("400", format!("{chunks}5\nhello\n0\n\n")),
        ("400", format!("{chunks}5\r\nhello0\r\n\r\n")),
        ("400", format!("{chunks}5\r\nhelloo\r\n0\r\n\r\n")),
        ("400", format!("{chunks}5;{long}")),
        ("400", format!("{chunks}fffffffffffffffff\r\n")),
        ("413", format!("{chunks}ffffffffff\r\n")),
        ("413", format!("{chunks}5\r\nhello\r\n9ffffe\r\n")),
        ("413", format!("POST / HTTP/1.1\r\n{h}Content-Length: 99999999999999999999999999\r\n\r\n{long}")),
        ("431", format!("GET /{long} HTTP/1.1\r\n{h}\r\n")),
        ("431", format!("GET / HTTP/1.1\r\n{h}X: {long}{long}{long}\r\n\r\n")),
        ("403", "GET / HTTP/1.1\r\nHost: evil.example:80\r\n\r\n".into()),
        ("403", "GET / HTTP/1.1\r\nHost: localhost.evil.example\r\n\r\n".into()),
    ];
    for (want, request) in broken {
        let (first, head, _) = raw(port, request.as_bytes());
        assert!(first.starts_with(&format!("HTTP/1.1 {want} ")) && head.contains("Connection: close"), "{request:.80}: {first}");
    }
    // those say nothing, or not enough, or never read; they stay there until the end
    let mut quiet: Vec<_> = (0..40).map(|_| call(port)).collect();
    for (i, c) in quiet.iter_mut().enumerate() {
        match i % 4 {
            0 => {}
            1 => c.write_all(b"GET /ec").unwrap(),
            2 => c.write_all(b"POST /body HTTP/1.1\r\nHost: localhost\r\nContent-Length: 50\r\n\r\nabc").unwrap(),
            _ => c.write_all(b"GET /big HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap(),
        }
    }
    let start = std::time::Instant::now();
    // 50 at a time, 100 requests each, some in tiny pieces
    std::thread::scope(|s| {
        for t in 0..50 {
            s.spawn(move || {
                let mut c = call(port);
                let mut r = BufReader::new(c.try_clone().unwrap());
                for i in 0..100 {
                    let request = format!("GET /echo?a={t}-{i} HTTP/1.1\r\nHost: localhost\r\n\r\n");
                    if i % 25 == 0 {
                        for b in request.as_bytes().chunks(7) {
                            c.write_all(b).unwrap();
                            std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                    } else {
                        c.write_all(request.as_bytes()).unwrap();
                    }
                    let (_, _, body) = answer(&mut r, false);
                    assert!(String::from_utf8(body).unwrap().contains(&format!("|{t}-{i}|")));
                }
            });
        }
    });
    assert!(start.elapsed().as_secs() < 8, "the slow ones blocked the others: {:?}", start.elapsed());
    // more than the system or the site want at once: the oldest quiet ones leave
    let crowd: Vec<_> = (0..200).map(|_| call(port)).collect();
    assert!(get(port, "/echo").0.contains("200"));
    drop(crowd);
    // an incomplete request ends after 10 seconds
    let mut c = quiet.swap_remove(1);
    let mut said = String::new();
    c.read_to_string(&mut said).unwrap();
    assert!(said.starts_with("HTTP/1.1 408 "), "[{said}] after {:?}, the site: {:?}", start.elapsed(), p.try_wait());
    // leaving in the middle
    for _ in 0..50 {
        let mut c = call(port);
        c.write_all(b"GET /big HTTP/1.1\r\nHost: localhost\r\n\r\nGET /big HT").unwrap();
    }
    // random letters
    let mut x = 88172645463325252u64;
    for _ in 0..300 {
        let mut c = call(port);
        let mut request = b"POST /echo?a=1 HTTP/1.1\r\nHost: localhost\r\nCookie: a=b\r\nContent-Length: 3\r\n\r\nabc".to_vec();
        for _ in 0..3 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let at = (x >> 8) as usize % request.len();
            request[at] = x as u8;
        }
        let _ = c.write_all(&request);
        let _ = c.shutdown(std::net::Shutdown::Write);
        let _ = c.read_to_end(&mut vec![]);
    }
    // mistakes of the program
    for path in ["/twice", "/ours", "/name", "/status"] {
        let first = get(port, path).0;
        assert_eq!(first, if path == "/twice" { "HTTP/1.1 200 OK" } else { "HTTP/1.1 404 Not Found" }, "{path}");
    }
    drop(quiet);
    assert_eq!(get(port, "/quit").2.len(), 5_000_000);
    let mut rest = String::new();
    out.read_to_string(&mut rest).unwrap();
    assert!(rest.starts_with("this page already has its answer\nthe header \"Content-Length\" is written by `answer` itself\n\"a b\" can't be the name of a header (use letters, digits and -)\nthe status of an answer goes from 200 to 599, not 99\ntrue "), "{rest}");
    assert!(p.wait().unwrap().success());
    std::fs::remove_dir_all(dir).unwrap();
}

// ---------------------------------------------------------------- files sent by visitors

const UPLOADS: &str = r#"
import web
make_folder("kept")
site = web.serve(0, max_mb = 40)
print(site.port)
old = web.File()
repeat
    page = site.next()
    try
        if page.path == "/quit"
            break
        elif page.path == "/old"
            old.read()
        elif page.path == "/none"
            page.file("nothing").save("kept/nothing")
        elif page.path == "/nowhere"
            page.file("f").save("no folder/x")
        elif page.path == "/over"
            page.text(page.file("f").save("kept/one.txt", replace = true))
        else
            out = "{page.get("a", "none")}|{page.all("b")}|"
            for f in page.files("f")
                old = f
                out += "\n{f.name}|{f.type}|{f.size}|{f.save("kept/" + f.safe_name)}|"
                if f.size < 100
                    out += f.read()
            page.text(out)
    catch e
        page.text("error: {e}", 500)
"#;
const FORM: &str = "Content-Type: multipart/form-data; boundary=XyZ\r\n";

/// The answer to a form, sent in pieces of this size.
fn form(port: u16, path: &str, head: &str, body: &[u8], chunked: Option<usize>) -> (String, String) {
    let mut request = format!("POST {path} HTTP/1.1\r\nHost: localhost\r\n{head}").into_bytes();
    if let Some(n) = chunked {
        request.extend(b"Transfer-Encoding: chunked\r\n\r\n");
        for c in body.chunks(n) {
            request.extend(format!("{:X}\r\n", c.len()).bytes());
            request.extend(c);
            request.extend(b"\r\n");
        }
        request.extend(b"0\r\n\r\n");
    } else {
        request.extend(format!("Content-Length: {}\r\n\r\n", body.len()).bytes());
        request.extend(body);
    }
    let (first, _, body) = raw(port, &request);
    (first[9..12].to_string(), body)
}
fn part(name: &str, file: &str, text: &str) -> String {
    format!("--XyZ\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{file}\"\r\nContent-Type: image/png\r\n\r\n{text}\r\n")
}

#[test]
fn files_from_visitors() {
    let _limit = limit::start();
    let (mut p, port, _out, dir) = start("files", UPLOADS);
    let ok = |body: &str, chunked| {
        let (status, said) = form(port, "/", FORM, body.as_bytes(), chunked);
        assert_eq!(status, "200", "{said}");
        said
    };
    // texts and files together, with what looks like a border, in pieces of every size
    let odd = "\r\n--XyY\r\n--Xy\r\n\r\n--\r";
    let all = format!("before\r\n--XyZ\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\né & +%\r\n=\r\n{}--XyZ\r\ncontent-disposition: Form-Data; name=b\r\n\r\n\r\n{}--XyZ--\r\nafter", part("f", "one.txt", odd), part("f", "", ""));
    for n in 0..60 {
        let said = ok(&all, if n == 0 { None } else { Some(n) });
        let name = match n {
            0 => "one.txt".to_string(),
            n => format!("one-{}.txt", n + 1),
        };
        assert_eq!(said, format!("é & +%\r\n=|[\"\"]|\none.txt|image/png|{}|kept/{name}|{odd}", odd.len()), "{n}");
        assert_eq!(std::fs::read_to_string(dir.join("kept").join(name)).unwrap(), odd);
    }
    let (status, said) = form(port, "/over", FORM, format!("{}--XyZ--", part("f", "x", "new")).as_bytes(), None);
    assert_eq!((status.as_str(), said.as_str()), ("200", "kept/one.txt"));
    assert_eq!(std::fs::read_to_string(dir.join("kept/one.txt")).unwrap(), "new");
    assert_eq!(std::fs::read_dir(dir.join("kept")).unwrap().count(), 60);

    // names made to do harm
    let long = "é".repeat(300) + ".jpeg";
    let cut = format!("{}.jpeg", "é".repeat(47));
    let names = [
        ("../../../etc/passwd", "passwd"), ("C:\\Users\\me\\cat.png", "cat.png"), ("..", "file"), ("...", "file"), (".htaccess", "htaccess"),
        ("a/..", "file"), ("con", "file-con"), ("NUL.txt", "file-NUL.txt"), ("com1.png", "file-com1.png"), ("a b  c'<%22>&;$(x)`|*?#%.png", "a-b-c-x-.png"),
        ("evil.html", "evil.html.txt"), ("evil.SVG", "evil.SVG.txt"), ("evil.html.", "evil.html.txt"), ("evil.html::$DATA", "evil.html-DATA"),
        ("-rf", "rf"), ("été 日本.png", "été-日本.png"), ("a\u{202e}gnp.exe", "a-gnp.exe"), ("x.tar.gz", "x.tar.gz"), (&long, &cut), ("\t", "file"), ("a.png ", "a.png"),
    ];
    let mut seen = std::collections::HashMap::new();
    for (name, want) in names {
        let said = ok(&format!("{}--XyZ--", part("f", name, "")), None);
        let n = seen.entry(want).and_modify(|n| *n += 1).or_insert(1);
        let (start, end) = want.rsplit_once('.').map_or((want, String::new()), |(a, b)| (a, format!(".{b}")));
        let want = if *n == 1 { want.to_string() } else { format!("{start}-{n}{end}") };
        assert!(said.ends_with(&format!("|kept/{want}|")), "{name}: {said}, not {want}");
        assert!(dir.join("kept").join(want).is_file(), "{name}");
    }

    // a big one, more than once
    let data: String = (0..30_000_000u32).map(|i| char::from(b'a' + (i % 23) as u8)).collect();
    for (chunked, name) in [(None, "big"), (Some(1_000_000), "big-2")] {
        let said = ok(&format!("{}--XyZ--", part("f", "big", &data)), chunked);
        assert!(said.ends_with(&format!("|30000000|kept/{name}|")), "{said:.300}");
        assert!(std::fs::read(dir.join("kept").join(name)).unwrap() == data.as_bytes());
    }
    #[cfg(unix)]
    {
        let o = Command::new("ps").args(["-o", "rss=", "-p", &p.id().to_string()]).output().unwrap();
        let kb: usize = String::from_utf8(o.stdout).unwrap().trim().parse().unwrap();
        assert!(kb < 30_000 || std::env::var_os("COLIBRI_CFLAGS").is_some(), "the files were in the memory: {kb} KB");
    }

    // broken ones
    let field = "--XyZ\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n";
    let many = field.repeat(1001) + "--XyZ--";
    let texts = format!("--XyZ\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n{}\r\n--XyZ--", "=".repeat(4_000_000));
    let lines = format!("--XyZ\r\nX: {}\r\n", "x".repeat(70_000));
    let big = format!("{}--XyZ--", part("f", "big", &data[..100].repeat(420_000)));
    for (status, body) in [
        ("400", ""), ("400", "--XyZ"), ("400", "--XyZ\r\n"), ("400", "--XyZ-"), ("400", "--xyz--"), ("400", "--XyZ\n\n--XyZ--"), ("400", "--XyZ \r\n\r\n--XyZ--"), ("400", field),
        ("400", "--XyZ\r\n\r\n\r\n--XyZ--"), ("400", "--XyZ\r\nContent-Disposition: form-data\r\n\r\n\r\n--XyZ--"), ("400", "--XyZ\r\nContent-Disposition: attachment; name=\"a\"\r\n\r\n\r\n--XyZ--"),
        ("400", "--XyZ\r\nContent-Disposition: form-data; name=\"a\"\r\nbad\r\n\r\n\r\n--XyZ--"), ("400", &part("f", "cut", "abc")), ("400", &lines), ("413", &many), ("413", &texts), ("413", &big),
    ] {
        for chunked in [None, Some(9999)] {
            assert_eq!(form(port, "/", FORM, body.as_bytes(), chunked).0, status, "{body:.80}");
        }
    }
    for head in ["Content-Type: multipart/form-data\r\n", "Content-Type: multipart/form-data; boundary=\r\n", &format!("Content-Type: multipart/form-data; boundary={}\r\n", "x".repeat(71))] {
        assert_eq!(form(port, "/", head, b"--XyZ--", None).0, "400", "{head}");
    }
    assert_eq!(form(port, "/", "Content-Type: Multipart/Form-Data; charset=x; boundary=\"a b\"\r\n", b"--a b\r\nContent-Disposition: form-data; name=a\r\n\r\nz\r\n--a b--", None).1, "z|[]|");
    // mistakes of the program
    let one = format!("{}--XyZ--", part("f", "x", "1"));
    for (path, want) in [("/old", "error: this file is gone: save it before the answer"), ("/none", "error: nobody sent this file (look first if its size is above 0)"), ("/nowhere", "error: can't write the file \"no folder/x\" (No such file or directory)")] {
        assert_eq!(form(port, path, FORM, one.as_bytes(), None), ("500".into(), want.into()));
    }

    // people who leave in the middle, or say nothing more; then random letters
    let mut quiet = vec![];
    for i in 0..40 {
        let mut c = call(port);
        write!(c, "POST / HTTP/1.1\r\nHost: localhost\r\n{FORM}Content-Length: 5000000\r\n\r\n{}", part("f", "x", &data[..200_000 + i])).unwrap();
        if i % 2 == 0 {
            quiet.push(c);
        }
    }
    let mut x = 88172645463325252u64;
    for i in 0..400 {
        let mut request = all.clone().into_bytes();
        for _ in 0..3 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let at = (x >> 8) as usize % request.len();
            request[at] = x as u8;
        }
        let status = form(port, "/", FORM, &request, if i % 2 == 0 { None } else { Some(1 + i % 50) }).0;
        assert!(["200", "400", "500"].contains(&status.as_str()), "{status}");
    }
    drop(quiet);
    get(port, "/quit");
    assert!(p.wait().unwrap().success());
    assert_eq!(std::fs::read_dir(dir.join("temp")).unwrap().count(), 0, "temporary files stay");
    std::fs::remove_dir_all(dir).unwrap();
}

// ---------------------------------------------------------------- https

/// A site with https, that answers what it was asked.
fn https_site(name: &str, how: &str) -> String {
    format!(
        r#"
import web
site = web.serve_https({how})
print(site.port)
print(site.address)
repeat
    page = site.next()
    if page.path == "/quit"
        break
    elif page.path == "/big"
        page.text("0123456789" * 500000)
    elif page.path == "/send"
        f = page.file("f")
        page.text("{{f.size}} {{len(f.read())}} {name}")
    elif page.path != "/lost"
        page.set_cookie("a", "b")
        page.text("{name} {{page.method}} {{page.path}} {{page.get("a")}} {{len(page.body)}}")
"#
    )
}
/// What curl says: its exit code, and what it got.
fn curl(args: &[&str]) -> (i32, String) {
    let o = Command::new("curl").args(["-q", "-s", "--noproxy", "*", "--max-time", "30"]).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned())
}

/// What this curl says first to a site with https.
fn first_message(how: &[&str]) -> Vec<u8> {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut args: Vec<String> = ["-4", "-k"].iter().chain(how).map(|a| a.to_string()).collect();
    args.push(format!("https://localhost:{}/", door.local_addr().unwrap().port()));
    let visitor = std::thread::spawn(move || curl(&args.iter().map(|a| a.as_str()).collect::<Vec<_>>()));
    let mut hello = vec![0; 5];
    let mut c = door.accept().unwrap().0;
    c.read_exact(&mut hello).unwrap();
    hello.resize(5 + (hello[3] as usize) * 256 + hello[4] as usize, 0);
    c.read_exact(&mut hello[5..]).unwrap();
    drop(c);
    visitor.join().unwrap();
    hello
}
/// The certificate of a file, without its base64.
fn certificate(file: &std::path::Path) -> Vec<u8> {
    let text = std::fs::read_to_string(file).unwrap();
    let letters = text.lines().filter(|l| !l.starts_with('-')).flat_map(|l| l.bytes()).filter(|b| *b != b'=');
    let (mut out, mut bits, mut n) = (vec![], 0u32, 0);
    for b in letters {
        let v = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|x| *x == b).unwrap();
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}

#[test]
fn https() {
    let _limit = limit::start();
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); // a port that is free
    let http = door.local_addr().unwrap().port();
    drop(door);
    let (mut p, port, mut out, dir) = start("https", &https_site("one", &format!("0, redirect = {http}")));
    let mut address = String::new();
    out.read_line(&mut address).unwrap();
    let address = address.trim();
    assert_eq!(address, format!("https://localhost:{port}"));
    let crt = dir.join("localhost.crt");
    let crt = crt.to_str().unwrap();
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&dir.join("localhost.key").metadata().unwrap().permissions()) & 0o777, 0o600);

    // the curl of Windows looks at certificates in its own way
    if cfg!(unix) {
        let (code, said) = curl(&["-i", "--cacert", crt, &format!("{address}/x?a=1")]);
        assert!(code == 0 && said.contains("; Secure") && said.ends_with("one GET /x 1 0"), "{code} {said}");
        assert_eq!(curl(&["--cacert", crt, &format!("https://127.0.0.1:{port}/")]).0, 0);
        assert_eq!(curl(&[address]).0, 60, "nobody knows this certificate");
        assert_ne!(curl(&["--cacert", crt, "--resolve", &format!("other.example:{port}:127.0.0.1"), &format!("https://other.example:{port}/")]).0, 0, "it is for another name");
    }
    for old in ["1.0", "1.1"] {
        assert_eq!(curl(&["-k", "--tlsv1.0", "--tls-max", old, address]).0, 35, "TLS {old}");
    }
    assert_eq!(curl(&["-k", "--tlsv1.2", "--tls-max", "1.2", address]).1, "one GET /  0");
    assert_eq!(curl(&["-k", &format!("{address}/big")]).1, "0123456789".repeat(500_000));
    // several on one connection, and big things in the other direction
    let all = curl(&["-k", &format!("{address}/a"), &format!("{address}/b"), &format!("{address}/lost"), &format!("{address}/c")]).1;
    assert!(all.contains("one GET /a  0one GET /b  0") && all.contains("404") && all.ends_with("one GET /c  0"), "{all}");
    std::fs::write(dir.join("data"), vec![b'x'; 9_000_000]).unwrap();
    let data = dir.join("data").to_str().unwrap().to_string();
    assert_eq!(curl(&["-k", "--data-binary", &format!("@{data}"), address]).1, "one POST /  9000000");
    for chunked in ["X-Nothing: 1", "Transfer-Encoding: chunked"] {
        assert_eq!(curl(&["-k", "-H", chunked, "-F", &format!("f=@{data}"), &format!("{address}/send")]).1, "9000000 9000000 one");
    }

    // without https: go to the same page with it, at both doors
    for door in [http, port] {
        let (first, head, _) = get(door, "/a%20b?c=%0a");
        assert!(first.contains(" 302 ") && head.contains(&format!("\r\nLocation: https://localhost:{port}/a%20b?c=%0a\r\n")), "{first} {head}");
        for (host, want) in [("localhost:1", "302"), ("evil.example", "403"), ("localhost/x", "403")] {
            assert!(raw(door, format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).0.contains(want), "{host}");
        }
        let (first, _, body) = raw(door, b"POST /send HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\n\r\nabcde");
        assert!(first.contains(" 302 ") && body.is_empty());
    }
    // except for the proof that certbot leaves here
    let proof = dir.join(".well-known/acme-challenge");
    std::fs::create_dir_all(&proof).unwrap();
    std::fs::write(proof.join("a-B_9"), "a-B_9.xyz").unwrap();
    std::fs::write(proof.join("a.txt"), "no").unwrap();
    assert_eq!(get(http, "/.well-known/acme-challenge/a-B_9").2, "a-B_9.xyz");
    for path in ["a.txt", "", "../../localhost.key", "%61-B_9", "nothing", ".."] {
        let (first, _, body) = get(http, &format!("/.well-known/acme-challenge/{path}"));
        assert!(!first.contains(" 200 ") && !body.contains("KEY"), "{path}: {first}");
    }

    // the first message of a real visitor, then the same with mistakes
    let hello = first_message(&[]);
    let mut x = 88172645463325252u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 8) as usize
    };
    // those say only a part of it; they stay there until the end
    let quiet: Vec<_> = (0..60).map(|i| {
        let mut c = call(port);
        c.write_all(&hello[..[0, 1, 3, 5, 40, hello.len() - 1][i % 6]]).unwrap();
        c
    }).collect();
    for i in 0..600 {
        let mut bytes = hello.clone();
        match i % 4 {
            0 => bytes = (0..next() % 3000).map(|_| next() as u8).collect(),
            1 => bytes[5..].iter_mut().for_each(|b| *b = next() as u8),
            _ => (0..1 + next() % 4).for_each(|_| {
                let at = next() % bytes.len();
                bytes[at] = next() as u8;
            }),
        }
        let mut c = call(port);
        let _ = c.write_all(&bytes);
        if i % 3 == 0 {
            let _ = c.write_all(&bytes); // nonsense after a good start
        }
        let _ = c.shutdown(std::net::Shutdown::Write);
        let _ = c.read_to_end(&mut vec![]);
    }
    // 50 at a time, while the slow ones are still there
    let start_time = std::time::Instant::now();
    std::thread::scope(|s| {
        for i in 0..50 {
            s.spawn(move || {
                let urls: Vec<String> = (0..10).map(|k| format!("{address}/{i}-{k}")).collect();
                let mut args = vec!["-k"];
                args.extend(urls.iter().map(|u| u.as_str()));
                let want: String = (0..10).map(|k| format!("one GET /{i}-{k}  0")).collect();
                assert_eq!(curl(&args).1, want);
            });
        }
    });
    assert!(start_time.elapsed().as_secs() < 9, "the slow ones blocked the others: {:?}", start_time.elapsed());
    drop(quiet);
    curl(&["-k", &format!("{address}/quit")]);
    assert!(p.wait().unwrap().success());

    // another start keeps the same certificate; then its files, for a second site
    let one = std::fs::read(crt).unwrap();
    let (mut p, port, _out, dir2) = start("https2", &https_site("two", "0"));
    curl(&["-k", &format!("https://localhost:{port}/quit")]);
    p.wait().unwrap();
    assert_ne!(one, std::fs::read(dir2.join("localhost.crt")).unwrap(), "each computer has its own");
    let pair = |dir: &std::path::Path, to: &str| {
        for end in ["key", "crt"] {
            std::fs::copy(dir.join(format!("localhost.{end}")), dir2.join(format!("{to}.{end}"))).unwrap();
        }
    };
    pair(&dir, "site");
    let program = https_site("three", "0, certificate = \"site.crt\", key = \"site.key\"");
    std::fs::write(dir2.join("three.coli"), program).unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg("three.coli").current_dir(&dir2).env("COLIBRI_LANG", "en").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let mut port = String::new();
    BufReader::new(p.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let address = format!("https://localhost:{}/", port.trim());
    // The files are looked at when a visitor comes, every 5 seconds at most. With TLS 1.2 the certificate
    // is not hidden, so it can be seen without asking curl, which is not the same on every system.
    let hello = first_message(&["--tls-max", "1.2"]);
    let (first, second) = (certificate(&dir.join("localhost.crt")), certificate(&dir2.join("localhost.crt")));
    let uses = || {
        let mut c = call(port.trim().parse().unwrap());
        c.write_all(&hello).unwrap();
        let _ = c.shutdown(std::net::Shutdown::Write);
        let mut said = vec![];
        let _ = c.read_to_end(&mut said);
        let has = |crt: &[u8]| said.windows(crt.len()).any(|w| w == crt);
        if has(&first) { "the first".into() } else if has(&second) { "the second".into() } else { format!("none, only {said:?}") }
    };
    let wait = || std::thread::sleep(std::time::Duration::from_millis(5200));
    assert_eq!(uses(), "the first");
    // a new certificate that is broken changes nothing, and it says so once; a good one is used at once
    std::fs::write(dir2.join("site.crt"), "-----BEGIN CERT").unwrap();
    for _ in 0..3 {
        wait();
        assert_eq!(uses(), "the first");
    }
    pair(&dir2, "site");
    wait();
    assert_eq!(uses(), "the second");
    assert_eq!(curl(&["-k", &address]).1, "three GET /  0");
    curl(&["-k", &format!("{address}quit")]);
    let mut said = String::new();
    p.stderr.take().unwrap().read_to_string(&mut said).unwrap();
    assert_eq!(said.replace('\r', ""), "the new certificate in \"site.crt\" doesn't work, the site goes on with the old one\n");
    assert!(p.wait().unwrap().success());

    // mistakes of the program
    pair(&dir, "site");
    pair(&dir2, "other");
    std::fs::write(dir2.join("text"), "hello").unwrap();
    std::fs::write(dir2.join("secret"), "-----BEGIN ENCRYPTED PRIVATE KEY-----\nMII=\n-----END ENCRYPTED PRIVATE KEY-----\n").unwrap();
    let program = r#"
import web
for pair in [["no", "no"], ["text", "site.key"], ["site.key", "site.crt"], ["site.crt", "text"], ["site.crt", ""], ["site.crt", "secret"], ["site.crt", "other.key"]]
    try
        web.serve_https(0, pair[0], pair[1])
    catch e
        print(e)
write_file("both", read_file("site.key") + read_file("site.crt"))
web.serve_https(0, "both").close()
delete_file("localhost.key")
web.serve_https(0)
"#;
    std::fs::write(dir2.join("bad.coli"), program).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_coli")).arg("run").arg("bad.coli").current_dir(&dir2).env("COLIBRI_LANG", "en").output().unwrap();
    let text = "is not a certificate that can be used here (it must start with -----BEGIN CERTIFICATE-----)";
    let key = "is not the key of a certificate (it must have a line -----BEGIN PRIVATE KEY-----)";
    let want = format!("can't read the file \"no\" (No such file or directory)\n\"text\" {text}\n\"site.key\" {text}\n\"text\" {key}\n\"site.crt\" {key}\nthe key \"secret\" has a password, and the site can't ask for it: save it without one\nthe key \"other.key\" is not the one of the certificate \"site.crt\"\nError on line 11: \"localhost.crt\" and \"localhost.key\" go together: delete the one that is alone\n");
    assert_eq!((String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap()).replace('\r', ""), want);
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(dir2).unwrap();
}

/// The API of the README and of the guides is examples/api.coli, and it really answers what they say.
#[test]
fn the_api_of_the_readme() {
    let _limit = limit::start();
    let text = |f: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap().replace("\r\n", "\n");
    let program = text("examples/api.coli");
    let (_, shown) = program.trim_end().split_once('\n').unwrap(); // without its first comment
    let pages = ["README.md", "README.fr.md", "GUIDE.md", "GUIDE.fr.md"].map(text);
    let talks = pages.each_ref().map(|t| t.split("```console\n").nth(1).unwrap().split("```").next().unwrap());
    for (t, talk) in pages.iter().zip(talks) {
        assert!(t.contains(&format!("```python\n{shown}\n```")) && talk == talks[0]);
    }
    let dir = std::env::temp_dir().join(format!("colibri-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("api.coli"), program.replace("web.serve(8000)", "web.serve(0)")).unwrap();
    let start = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_coli"));
        let mut p = c.args(["run", "api.coli"]).current_dir(&dir).env("COLIBRI_LANG", "en").stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(p.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let port: Option<u16> = line.trim().rsplit(':').next().unwrap().parse().ok();
        if port.is_none() {
            p.wait().unwrap(); // the other one may need an instant to end
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Some((p, port?))
    };
    let ask = |port: u16, path: &str, body: Option<&str>| {
        let (method, body) = (if body.is_some() { "POST" } else { "GET" }, body.unwrap_or(""));
        let (first, _, said) = raw(port, format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
        (first.split(' ').nth(1).unwrap().to_string(), said)
    };
    let (mut p, port) = start().expect("the API starts");
    let mut lines = talks[0].lines();
    let mut answers = vec![];
    while let Some(l) = lines.next() {
        let asked = l.strip_prefix("$ curl localhost:8000").unwrap();
        let (path, body) = asked.split_once(" -d ").map_or((asked, None), |(p, b)| (p, Some(b.trim_matches('\''))));
        let (status, said) = ask(port, path, body);
        assert_eq!(said, lines.next().unwrap(), "{l}");
        answers.push(status);
    }
    assert_eq!(answers, ["201", "200", "200", "404"]);
    assert_eq!(ask(port, "/notes", Some("{\"text\": ")).0, "400");
    assert_eq!(ask(port, "/notes", Some("{\"other\": 1}")), ("400".into(), "{\"error\": \"there is no \\\"text\\\" in this JSON\"}".into()));
    // Killed without a word, it still knows its notes. On Windows `coli` is not the program, that has the file:
    // if it didn't end with `coli`, the second one could never open it.
    p.kill().unwrap();
    p.wait().unwrap();
    let mut p = (0..100)
        .find_map(|_| {
            let (again, port) = start()?;
            assert_eq!(ask(port, "/notes/1", None).1, "{\"id\": 1, \"text\": \"Buy milk\"}");
            Some(again)
        })
        .expect("the program goes on without `coli`");
    p.kill().unwrap();
    p.wait().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
