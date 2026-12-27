//! The official packages: for `coli find`, and for the web page, that has no files.

macro_rules! all {
    ($($name:literal)*) => { [$(($name, include_str!(concat!("../packages/", $name, "/", $name, ".coli")))),*] };
}
pub const ALL: [(&str, &str); 10] = all!("table" "chart" "csv" "stats" "dates" "pattern" "terminal" "luck" "markdown" "tiles");

/// What a package is for: the first line of its file, without the #.
pub fn about(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim_start_matches(['#', ' '])
}
