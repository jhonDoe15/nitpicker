//! The sentence that ends a finding's message with the entry that would accept it, as
//! `shared/messages/exception-sentence.mts` words it.
use super::names::normalize_function_name;
use crate::project::is_js_space;
use regex::Regex;
use std::sync::LazyLock;

static SENTENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?s)If this is intended, add \{.*\} to "(?:python\.)?exceptions" "#,
        r"in nitpicker\.config\.json\.$"
    ))
    .expect("the sentence")
});

/// The entry a message offers, for one rule and path and, where the rule takes one, a function or a name.
#[derive(Clone, Copy, Default)]
pub struct Entry<'e> {
    pub rule: &'e str,
    pub path: &'e str,
    /// A glob to offer as it is, in place of the path.
    pub glob: Option<&'e str>,
    pub function: Option<&'e str>,
    pub name: Option<&'e str>,
}

/// The path as a glob that matches it alone.
pub fn escape_glob(path: &str) -> String {
    path.chars().fold(String::new(), |mut glob, character| {
        if r"{}[],*?\".contains(character) {
            glob.push('\\');
        }
        glob.push(character);
        glob
    })
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).expect("json")
}

impl Entry<'_> {
    pub fn sentence(&self) -> String {
        let optional = |key: &str, value: Option<String>| {
            value.map_or_else(String::new, |value| format!(",\"{key}\":{}", quoted(&value)))
        };
        format!(
            "If this is intended, add {{\"rule\":{},\"paths\":[{}]{}{},\"reason\":\"...\"}} to \"exceptions\" in \
             nitpicker.config.json.",
            quoted(self.rule),
            quoted(&self.glob.map_or_else(|| escape_glob(self.path), String::from)),
            optional("function", self.function.map(normalize_function_name)),
            optional("name", self.name.map(String::from)),
        )
    }
}

pub fn has_sentence(message: &str) -> bool {
    SENTENCE.is_match(message)
}

/// The message as a sentence of its own, then `sentence`.
pub fn append(message: &str, sentence: &str) -> String {
    let trimmed = message.trim_end_matches(is_js_space);
    format!("{}. {sentence}", trimmed.strip_suffix('.').unwrap_or(trimmed))
}

/// The message with `text` before its sentence, or at its end where it has none.
pub fn insert_before(message: &str, text: &str) -> String {
    match SENTENCE.find(message) {
        Some(route) => format!("{}{text} {}", &message[..route.start()], route.as_str()),
        None => format!("{message} {text}"),
    }
}
