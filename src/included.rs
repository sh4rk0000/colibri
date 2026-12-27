//! The files that come with Colibri: `import web`, `import json`... They are written in Colibri
//! too, on top of a few functions in C (their names start with `_`, and only they can use them).

use std::path::Path;

pub struct Included {
    pub name: &'static str,
    pub text: &'static str,
    /// goes in the program only when it is imported
    pub c: &'static str,
}
pub const ALL: &[Included] = &[
    Included { name: "json", text: include_str!("../included/json.coli"), c: include_str!("../included/json.c") },
    Included { name: "web", text: include_str!("../included/web.coli"), c: include_str!("../included/web.c") },
    Included { name: "net", text: include_str!("../included/net.coli"), c: include_str!("../included/net.c") },
];
pub fn find(path: &Path) -> Option<&'static Included> {
    ALL.iter().find(|m| Path::new(m.name) == path)
}

/// t: text, i: whole number, d: decimal, b: true or false, T: list of texts, a: anything, ' ': nothing
pub struct Native {
    name: &'static str,
    pub takes: &'static str,
    pub gives: char,
}
const fn n(name: &'static str, takes: &'static str, gives: char) -> Native {
    Native { name, takes, gives }
}
const NATIVES: &[Native] = &[
    n("_json_cut", "t", 'T'),
    n("_json_show", "a", 't'),
    n("_web_run", "tttt", 't'),
    n("_web_encode", "t", 't'),
    n("_net_connect", "tid", 'i'),
    n("_net_listen", "ti", 'i'),
    n("_net_send", "it", 'b'),
    n("_net_line", "id", 't'),
    n("_net_some", "id", 't'),
    n("_net_open", "i", 'b'),
    n("_net_next", "id", 'i'),
    n("_net_news", "i", 't'),
    n("_net_text", "i", 't'),
    n("_net_host", "i", 't'),
    n("_net_port", "i", 'i'),
    n("_net_close", "i", ' '),
    n("_udp_open", "ti", 'i'),
    n("_udp_send", "itit", ' '),
    n("_udp_read", "id", 't'),
];
pub fn native(name: &str) -> Option<&'static Native> {
    if !name.starts_with('_') {
        return None;
    }
    NATIVES.iter().find(|n| n.name == name)
}
