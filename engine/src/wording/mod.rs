pub mod things;
pub mod verbs;

use regex::Regex;
use std::sync::LazyLock;

pub static CASE_CHANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new("([a-z0-9])([A-Z])").expect("pattern"));

pub fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for character in name.chars() {
        if !character.is_alphanumeric() || character.is_ascii_uppercase() {
            words.push(String::new());
        }
        if character.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.push(character.to_ascii_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

pub fn has_word(text: &str, known: &[&str]) -> bool {
    words(text).iter().any(|word| known.contains(&word.as_str()))
}

pub fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map_or_default(|first| first.to_uppercase().chain(letters).collect())
}

/// `` `a`, `b` and `c` ``.
pub fn quoted_list(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => quoted.concat(),
    }
}

pub fn decapitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map_or_default(|first| first.to_lowercase().chain(letters).collect())
}

pub fn mirrored_comparison(operator: &str) -> &str {
    match operator {
        "<" => ">",
        ">" => "<",
        "<=" => ">=",
        ">=" => "<=",
        other => other,
    }
}

/// Whether the text holds one of the words as a regular expression with the flags `iu` finds it.
pub fn contains_folded(text: &str, words: &[&str]) -> bool {
    let folded: String = text
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| if character == '\u{17f}' { 's' } else { character })
        .collect();
    words.iter().any(|word| folded.contains(word))
}
