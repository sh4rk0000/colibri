//! Cuts a JSON text in pieces, like included/json.c. For the web page, and for what GitHub answers.

pub struct Cut<'a> {
    b: &'a [u8],
    p: usize,
    depth: u32,
    pub out: Vec<String>,
}
type R<T> = Result<T, &'static str>;

impl<'a> Cut<'a> {
    pub fn new(t: &'a str) -> Self {
        let b = t.as_bytes();
        Cut { b, p: if b.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 }, depth: 0, out: vec![] }
    }
    #[allow(dead_code)] // only for the web page
    pub fn row(&self) -> usize {
        1 + self.b[..self.p.min(self.b.len())].iter().filter(|c| **c == b'\n').count()
    }
    pub fn all(&mut self) -> R<()> {
        self.value()?;
        self.space();
        if self.p != self.b.len() { Err("there is something after the end") } else { Ok(()) }
    }
    fn peek(&self) -> u8 {
        self.b.get(self.p).copied().unwrap_or(0)
    }
    fn next(&mut self) -> u8 {
        let c = self.peek();
        self.p = (self.p + 1).min(self.b.len());
        c
    }
    fn space(&mut self) {
        while matches!(self.peek(), b' ' | b'\n' | b'\t' | b'\r') {
            self.p += 1;
        }
    }
    fn hex(&mut self) -> R<u32> {
        (0..4).try_fold(0, |v, _| Ok(v * 16 + (self.next() as char).to_digit(16).ok_or("\\u needs 4 digits after it")?))
    }
    fn string(&mut self, kind: char) -> R<()> {
        let mut s = vec![kind as u8];
        self.p += 1;
        loop {
            if self.p == self.b.len() {
                return Err("a text is never closed");
            }
            match self.peek() {
                c if c < 32 => return Err("a text goes on after the end of its line"),
                b'"' => break,
                b'\\' => {
                    self.p += 1;
                    let c = self.next();
                    if let Some(i) = b"\"\\/bfnrt".iter().position(|x| *x == c && c != 0) {
                        s.push(b"\"\\/\x08\x0c\n\r\t"[i]);
                    } else if c == b'u' {
                        let mut u = self.hex()?;
                        if (0xD800..0xDC00).contains(&u) && self.b[self.p..].len() >= 6 && self.b[self.p..].starts_with(b"\\u") {
                            let back = self.p;
                            self.p += 2;
                            let low = self.hex()?;
                            if (0xDC00..0xE000).contains(&low) {
                                u = 0x10000 + ((u - 0xD800) << 10) + (low - 0xDC00);
                            } else {
                                self.p = back;
                            }
                        }
                        let c = char::from_u32(u).unwrap_or('\u{FFFD}');
                        s.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                    } else {
                        return Err("\\ must be followed by one of \" \\ / b f n r t u");
                    }
                }
                c => {
                    s.push(c);
                    self.p += 1;
                }
            }
        }
        self.p += 1;
        self.out.push(String::from_utf8(s).unwrap());
        Ok(())
    }
    fn value(&mut self) -> R<()> {
        self.space();
        if self.p == self.b.len() {
            return Err("it stops too early");
        }
        let c = self.peek();
        if c == b'{' || c == b'[' {
            self.depth += 1;
            if self.depth > 500 {
                return Err("too many levels");
            }
            let close = c + 2;
            self.out.push((c as char).to_string());
            self.p += 1;
            self.space();
            if self.peek() == close {
                self.p += 1;
            } else {
                loop {
                    if c == b'{' {
                        self.space();
                        if self.peek() != b'"' {
                            return Err("a name between \" \" is missing");
                        }
                        self.string('k')?;
                        self.space();
                        if self.peek() != b':' {
                            return Err("a `:` is missing after a name");
                        }
                        self.p += 1;
                    }
                    self.value()?;
                    self.space();
                    match self.peek() {
                        b',' => self.p += 1,
                        x if x == close => {
                            self.p += 1;
                            break;
                        }
                        _ => return Err(if c == b'{' { "a `,` or a `}` is missing" } else { "a `,` or a `]` is missing" }),
                    }
                }
            }
            self.out.push("]".into());
            self.depth -= 1;
            return Ok(());
        }
        if c == b'"' {
            return self.string('s');
        }
        for w in ["true", "false", "null"] {
            if self.b[self.p..].starts_with(w.as_bytes()) {
                self.out.push(format!("{}{w}", if w == "null" { "0" } else { "b" }));
                self.p += w.len();
                return Ok(());
            }
        }
        let start = self.p;
        if c == b'-' {
            self.p += 1;
        }
        let first = self.p;
        while self.peek().is_ascii_digit() {
            self.p += 1;
        }
        if self.p == first {
            self.p = start;
            return Err("a value is missing, or a text without \" \"");
        }
        if self.peek() == b'.' {
            self.p += 1;
        }
        while matches!(self.peek(), b'0'..=b'9' | b'e' | b'E') || (matches!(self.peek(), b'+' | b'-') && matches!(self.b[self.p - 1], b'e' | b'E')) {
            self.p += 1;
        }
        self.out.push(format!("n{}", std::str::from_utf8(&self.b[start..self.p]).unwrap()));
        Ok(())
    }
}
