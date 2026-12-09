//! The name helpers of the affix rules: `nameText`, `wordsOf` and the word sets, plus the small node helpers they share.
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

const DIRECTORY: &[&str] = &["path", "pathname", "dir", "dirname", "directory", "folder", "root", "base", "route", "pkg", "cwd", "home", "homedir", "tmpdir"];
const HOST: &[&str] = &["domain", "host", "hostname", "origin"];
const LOCATION_EXTRA: &[&str] = &["url", "href", "uri", "specifier", "importer", "filename"];
const NULLISH_WRAPPERS: &[&str] = &["ChainExpression", "TSNonNullExpression", "TSAsExpression"];

static LOCATION: LazyLock<HashSet<&str>> = LazyLock::new(|| DIRECTORY.iter().chain(HOST).chain(LOCATION_EXTRA).copied().collect());

/// `unwrapped` of syntax-views: through optional chains, `!` and `as`.
pub fn unwrapped(mut node: Node) -> Node {
    while NULLISH_WRAPPERS.contains(&node.kind()) {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// A template element's cooked text; `None` when the escape is invalid.
pub fn cooked(quasi: Node) -> Option<String> {
    match quasi.get("value") {
        Value::Node(index) => quasi.view.at(index).text("cooked").map(|text| text.into_owned()),
        _ => None,
    }
}

fn is_js_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn is_separator(c: char) -> bool {
    c == '_' || c == '-' || is_js_space(c)
}

fn is_lower_digit(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// `wordsOf` of the shared naming helpers.
pub fn words_of(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut words = Vec::new();
    let mut current = String::new();
    for (index, &c) in chars.iter().enumerate() {
        if is_separator(c) {
            words.push(std::mem::take(&mut current));
            continue;
        }
        if index > 0 && !current.is_empty() {
            let previous = chars[index - 1];
            let next_lower = chars.get(index + 1).is_some_and(|next| next.is_ascii_lowercase());
            let split = (is_lower_digit(previous) && c.is_ascii_uppercase()) || (previous.is_ascii_uppercase() && c.is_ascii_uppercase() && next_lower);
            if split {
                words.push(std::mem::take(&mut current));
            }
        }
        current.push(c);
    }
    words.push(current);
    words.into_iter().filter(|word| !word.is_empty()).map(|word| word.to_lowercase()).collect()
}

/// `nameText`: the name a node ends in, through calls, chains, `!` and `as`.
pub fn name_text(node: Node) -> Option<String> {
    let mut current = node;
    loop {
        match current.kind() {
            "Identifier" => return current.name().map(|name| name.into_owned()),
            "MemberExpression" => {
                let property = current.node("property").filter(|property| property.is("Identifier"));
                return match property {
                    Some(property) if !current.flag("computed") => property.name().map(|name| name.into_owned()),
                    _ => None,
                };
            }
            "CallExpression" => current = current.node("callee")?,
            "ChainExpression" | "TSNonNullExpression" | "TSAsExpression" => current = current.node("expression")?,
            _ => return None,
        }
    }
}

fn name_has(node: Node, words: &dyn Fn(&str) -> bool) -> bool {
    let Some(name) = name_text(node) else { return false };
    let parts = words_of(&name);
    let last = parts.last().map(String::as_str).unwrap_or("");
    words(last) || (last == "name" && parts.len() >= 2 && parts[parts.len() - 2] == "package")
}

pub fn is_directory_name(node: Node) -> bool {
    name_has(node, &|word| DIRECTORY.contains(&word))
}

pub fn is_host_name(node: Node) -> bool {
    name_has(node, &|word| HOST.contains(&word))
}

pub fn is_location_name(node: Node) -> bool {
    name_has(node, &|word| LOCATION.contains(word))
}

pub fn is_prefix_name(node: Node) -> bool {
    name_text(node).is_some_and(|name| name.to_lowercase() == "prefix")
}
