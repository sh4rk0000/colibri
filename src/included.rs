//! The files that come with Colibri: `import web`, `import json`... They are written in Colibri
//! too, on top of a few functions in C (their names start with `_`, and only they can use them).

use std::path::Path;

pub struct Included {
    pub name: &'static str,
    pub text: &'static str,
    /// goes in the program only when it is imported
    pub c: &'static str,
    /// What only serves inside the module: a program can't use it, and no message shows it.
    pub hidden: &'static [&'static str],
}
/// The page to try Colibri runs programs without C: there, these files would only be weight.
macro_rules! c {
    ($($file:literal),*) => { if cfg!(target_arch = "wasm32") { "" } else { concat!($(include_str!($file)),*) } };
}
/// A module comes after those that it imports.
pub const ALL: &[Included] = &[
    Included {
        name: "json",
        text: include_str!("../included/json.coli"),
        c: c!("../included/json.c"),
        hidden: &["to_number", "Json.value", "Json.names", "Json.parts", "Json.look", "Json.follow", "Json.place"],
    },
    Included {
        name: "net",
        text: include_str!("../included/net.coli"),
        c: c!("../included/net.c"),
        hidden: &["Client.id", "Server.id", "Udp.id"],
    },
    Included {
        name: "web",
        text: include_str!("../included/web.coli"),
        c: c!("../included/web.c"),
        hidden: &[
            "ask_for", "File.site", "File.id", "Page.site", "Page.head", "Page.more", "Page.answered", "Page.waiting", "Folder", "Site.id",
            "Site.folders", "Site.last", "Site.sent", "started",
        ],
    },
    Included {
        name: "store",
        text: include_str!("../included/store.coli"),
        c: c!("../included/store.c"),
        hidden: &["ready", "Store.id", "Store.values"],
    },
    Included {
        name: "game",
        text: include_str!("../included/game.coli"),
        c: c!(
            "../included/game.c",
            "../included/game_pictures.c",
            "../included/game_sound.c",
            "../included/game_paint.c",
            "../included/game_system.c",
            "../included/game_card.c"
        ),
        hidden: &[],
    },
    Included {
        name: "ui",
        text: include_str!("../included/ui.coli"),
        c: "",
        hidden: &[
            "Look", "State", "s", "margin", "gap", "tall", "small", "letters", "need_window", "start", "finish",
            "page_bar", "numbers", "side_place", "end_row", "place", "width_left", "me", "inside", "touch", "used",
            "box", "ring", "middle", "fitting", "cut", "first", "after", "wrap", "near", "letter_x", "letter_at",
            "edit", "word_start", "word_end", "menu_mouse", "menu_draw",
        ],
    },
];
pub fn find(path: &Path) -> Option<&'static Included> {
    ALL.iter().find(|m| Path::new(m.name) == path)
}

/// Is it one of the names that a program doesn't see? Like "ui.box" or "store.Store.id".
pub fn hidden(long: &str) -> bool {
    let Some((module, name)) = long.split_once('.') else { return false };
    ALL.iter().any(|m| m.name == module && m.hidden.contains(&name))
}

/// t: text, i: whole number, d: decimal, b: true or false, T: list of texts, I: list of whole numbers, D: list of decimals, a: anything, ' ': nothing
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
    n("_web_run", "ttttt", 't'),
    n("_web_encode", "t", 't'),
    n("_web_fields", "tt", 'T'),
    n("_web_headers", "tt", 'T'),
    n("_web_cookies", "tt", 'T'),
    n("_web_header", "tt", 't'),
    n("_web_place", "t", 't'),
    n("_site_open", "ibi", 'i'),
    n("_site_https", "itti", ' '),
    n("_site_uploads", "i", 'T'),
    n("_site_file_text", "ii", 't'),
    n("_site_save", "iitb", 't'),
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
    n("_game_open", "tiib", ' '),
    n("_game_running", "d", 'b'),
    n("_game_close", "", ' '),
    n("_game_full_screen", "b", ' '),
    n("_game_size", "b", 'i'),
    n("_game_clip", "dddd", ' '),
    n("_game_clear", "t", ' '),
    n("_game_rect", "ddddtd", ' '),
    n("_game_pixels", "Iii", ' '),
    n("_game_circle", "dddt", ' '),
    n("_game_triangles", "Dtb", ' '),
    n("_game_line", "ddddtd", ' '),
    n("_game_text", "tddtd", ' '),
    n("_game_text_width", "td", 'd'),
    n("_game_image", "tddddbbiid", ' '),
    n("_game_image_size", "tb", 'i'),
    n("_game_make_picture", "tIii", ' '),
    n("_game_has_card", "", 'b'),
    n("_game_key", "ti", 'b'),
    n("_game_typed", "", 't'),
    n("_game_edits", "", 'T'),
    n("_game_writing", "", ' '),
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
