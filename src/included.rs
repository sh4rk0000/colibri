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
    Included {
        name: "game",
        text: include_str!("../included/game.coli"),
        c: concat!(
            include_str!("../included/game.c"),
            include_str!("../included/game_pictures.c"),
            include_str!("../included/game_sound.c"),
            include_str!("../included/game_system.c")
        ),
    },
    Included { name: "ui", text: include_str!("../included/ui.coli"), c: "" }, // on top of game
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
impl Native {
    /// The module, if it can't be used by several cores at once.
    pub fn alone(&self) -> Option<&str> {
        let module = self.name[1..].split('_').next()?;
        match module {
            "json" | "web" => None,
            "udp" => Some("net"),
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
    n("_game_open", "tiib", ' '),
    n("_game_running", "d", 'b'),
    n("_game_close", "", ' '),
    n("_game_full_screen", "b", ' '),
    n("_game_size", "b", 'i'),
    n("_game_clip", "dddd", ' '),
    n("_game_clear", "t", ' '),
    n("_game_rect", "ddddtd", ' '),
    n("_game_circle", "dddt", ' '),
    n("_game_line", "ddddtd", ' '),
    n("_game_text", "tddtd", ' '),
    n("_game_text_width", "td", 'd'),
    n("_game_image", "tddddbbiid", ' '),
    n("_game_image_size", "tb", 'i'),
    n("_game_key", "ti", 'b'),
    n("_game_typed", "", 't'),
    n("_game_edits", "", 'T'),
    n("_game_copy", "t", ' '),
    n("_game_paste", "", 't'),
    n("_game_mouse", "b", 'i'),
    n("_game_button", "tb", 'b'),
    n("_game_wheel", "", 'd'),
    n("_game_pad", "tib", 'b'),
    n("_game_stick", "ti", 'd'),
    n("_game_has_pad", "i", 'b'),
    n("_game_pixel", "dd", 't'),
    n("_game_sound", "td", ' '),
    n("_game_music", "td", ' '),
    n("_game_stop_music", "", ' '),
    n("_game_beep", "ddd", ' '),
    n("_game_caller", "", 'i'),
];
pub fn native(name: &str) -> Option<&'static Native> {
    if !name.starts_with('_') {
        return None;
    }
    NATIVES.iter().find(|n| n.name == name)
}
