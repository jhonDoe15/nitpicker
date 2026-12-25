use super::super::catches::shapes::unwrap;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static LOG_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:sys)?log(?:s|ger|gers|ging)?$").expect("word"));

pub fn member_name(node: Node) -> Option<String> {
    let property = node.node("property")?;
    if node.flag("computed") || !(property.is("Identifier") || property.is("PrivateIdentifier")) {
        return None;
    }
    property.name().map(|name| name.to_string())
}

pub fn last_name(node: Node) -> Option<String> {
    let mut value = unwrap(node);
    while value.is("CallExpression") {
        value = unwrap(value.node("callee")?);
    }
    match value.kind() {
        "Identifier" => value.name().map(|name| name.to_string()),
        "MemberExpression" => member_name(value),
        _ => None,
    }
}

pub fn callee_name(call: Node) -> Option<String> {
    last_name(call.node("callee")?)
}

fn words(run: &str) -> Vec<String> {
    let letters: Vec<char> = run.chars().collect();
    let mut found = vec![String::new()];
    for (at, letter) in letters.iter().enumerate() {
        let after_lower = at > 0 && letters[at - 1].is_ascii_lowercase();
        let ends_acronym = at > 0 && letters.get(at + 1).is_some_and(char::is_ascii_lowercase);
        if letter.is_ascii_uppercase() && (after_lower || ends_acronym) {
            found.push(String::new());
        }
        if let Some(word) = found.last_mut() {
            word.push(letter.to_ascii_lowercase());
        }
    }
    found
}

fn words_of(text: &str) -> Vec<String> {
    text.split(|letter: char| !letter.is_ascii_alphabetic())
        .flat_map(words)
        .collect()
}

fn has_any(found: &[String], list: &[&str]) -> bool {
    found.iter().any(|word| list.contains(&word.as_str()))
}

pub fn says_failure(text: &str) -> bool {
    let found = words_of(text);
    has_any(&found, &["fail", "failed", "failure", "error", "errored"]) && !has_any(&found, &["no", "not", "without"])
}

pub fn is_failure_name(name: &str) -> bool {
    let settings = ["default", "defaults", "fallback", "max", "limit", "ignore", "ignored"];
    says_failure(name) && !has_any(&words_of(name), &settings)
}

pub fn names_log(receiver: &str) -> bool {
    receiver
        .split(|letter: char| !letter.is_ascii_alphabetic())
        .flat_map(words)
        .any(|word| LOG_WORD.is_match(&word))
}
