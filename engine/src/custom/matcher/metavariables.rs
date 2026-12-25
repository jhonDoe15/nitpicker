//! Metavariables: `$NAME` stands for one node, `$$$NAME` for any number of them, `$_` and `$$$_` for nodes that
//! are not kept.
use std::sync::LazyLock;

static NAMED: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\$(?:\$\$)?([A-Z_][A-Z0-9_]*)").expect("regex"));

pub fn pattern() -> &'static regex::Regex {
    &NAMED
}

/// The names a snippet captures, without the `$` signs, in order of first use.
pub fn captured(snippet: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for found in NAMED.captures_iter(snippet) {
        let name = &found[1];
        if name != "_" && !names.iter().any(|seen| seen == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// The metavariables a text uses, with the byte offset of each.
pub fn used(text: &str) -> Vec<(usize, String)> {
    NAMED
        .captures_iter(text)
        .filter(|found| &found[1] != "_")
        .map(|found| (found.get(0).map_or(0, |all| all.start()), found[1].to_string()))
        .collect()
}

/// The name in a `where` key or a `report` value, written `$NAME`.
pub fn name(written: &str) -> Option<&str> {
    let name = written.strip_prefix("$$$").or_else(|| written.strip_prefix('$'))?;
    let valid = name.starts_with(|first: char| first.is_ascii_uppercase() || first == '_')
        && name
            .chars()
            .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    (valid && name != "_").then_some(name)
}
