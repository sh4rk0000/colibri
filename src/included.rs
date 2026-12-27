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
    Included { name: "net", text: include_str!("../included/net.coli"), c: include_str!("../included/net.c") },
    Included { name: "web", text: include_str!("../included/web.coli"), c: include_str!("../included/web.c") }, // after net
    Included { name: "store", text: include_str!("../included/store.coli"), c: include_str!("../included/store.c") }, // after json
    Included { name: "game", text: include_str!("../included/game.coli"), c: include_str!("../included/game.c") },
];
pub fn find(path: &Path) -> Option<&'static Included> {
    ALL.iter().find(|m| Path::new(m.name) == path)
}

/// t: text, i: whole number, d: decimal, b: true or false, T: list of texts, I: list of whole numbers, a: anything, ' ': nothing
pub struct Native {
    name: &'static str,
    pub takes: &'static str,
    pub gives: char,
}
impl Native {
    /// The module, if it can't be used by several cores at once.
    pub fn alone(&self) -> Option<&str> {
        let module = self.name[1..].split('_').next()?;
        match module {
            "json" | "web" => None,
            "udp" => Some("net"),
            "site" => Some("web"),
            m => Some(m),
        }
    }
}
const fn n(name: &'static str, takes: &'static str, gives: char) -> Native {
    Native { name, takes, gives }
}
const NATIVES: &[Native] = &[
    n("_json_cut", "t", 'T'),
    n("_json_show", "a", 't'),
    n("_web_run", "tttt", 't'),
    n("_web_encode", "t", 't'),
    n("_web_fields", "tt", 'T'),
    n("_web_headers", "tt", 'T'),
    n("_web_cookies", "tt", 'T'),
    n("_web_header", "tt", 't'),
    n("_web_place", "t", 't'),
    n("_site_open", "ib", 'i'),
    n("_site_port", "i", 'i'),
    n("_site_next", "id", 'b'),
    n("_site_part", "ii", 't'),
    n("_site_answer", "iittt", ' '),
    n("_site_file", "ittt", 'b'),
    n("_site_close", "i", ' '),
    n("_store_open", "tab", 'i'),
    n("_store_change", "iatta", ' '),
    n("_store_read", "iata", ' '),
    n("_store_close", "i", ' '),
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
    n("_game_open", "tii", ' '),
    n("_game_running", "", 'b'),
    n("_game_close", "", ' '),
    n("_game_clear", "t", ' '),
    n("_game_rect", "ddddt", ' '),
    n("_game_pixels", "Iii", ' '),
    n("_game_circle", "dddt", ' '),
    n("_game_line", "ddddtd", ' '),
    n("_game_text", "tddtd", ' '),
    n("_game_text_width", "td", 'd'),
    n("_game_image", "tddd", ' '),
    n("_game_image_size", "tb", 'i'),
    n("_game_key", "tb", 'b'),
    n("_game_mouse", "i", 'i'),
    n("_game_pixel", "dd", 't'),
    n("_game_sound", "t", ' '),
    n("_game_beep", "dd", ' '),
];
pub fn native(name: &str) -> Option<&'static Native> {
    if !name.starts_with('_') {
        return None;
    }
    NATIVES.iter().find(|n| n.name == name)
}
