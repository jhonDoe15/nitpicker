//! The limits on the size of functions, files, folders and classes, for every language. Their numbers and texts are in
//! `shared/limits/limits.json`, which the analyzers written in TypeScript read too.
pub mod classes;
pub mod depth;
pub mod files;
pub mod functions;
#[cfg(test)]
mod tests;

use super::exceptions::sentence::Entry;
use super::rows::{Ratchet, Row};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// What a finding says when a value is over the limit, when it grew since the base, and when it is as large as there.
/// `{name}` stands for a value, and what is between `⟦` and `⟧` is the way out that the finding offers.
#[derive(Deserialize)]
pub struct Text {
    found: String,
    grew: String,
    held: String,
}

#[derive(Deserialize)]
pub struct Limit {
    pub rule: String,
    pub limit: usize,
    #[serde(flatten)]
    pub text: Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Functions {
    pub lines: Limit,
    pub statements: Limit,
    pub max_control_nesting: Limit,
    pub parameters: Limit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileLines {
    /// For a test file.
    pub test_limit: usize,
    #[serde(flatten)]
    pub limit: Limit,
}

#[derive(Deserialize)]
pub struct FolderDepth {
    pub rule: String,
    /// By language.
    pub limits: BTreeMap<String, usize>,
    #[serde(flatten)]
    pub text: Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sizes {
    pub file_lines: FileLines,
    pub line_length: Limit,
    pub folder_files: Limit,
    pub folder_depth: FolderDepth,
    pub class_methods: Limit,
    pub class_fields: Limit,
    pub inheritance_depth: Limit,
}

/// What a component without a story is told, and what while most of the others have none either.
#[derive(Deserialize)]
pub struct ComponentStory {
    pub rule: String,
    pub found: String,
    pub unenforced: String,
}

#[derive(Deserialize)]
pub struct Script {
    pub rule: String,
    pub found: String,
}

/// What each file of a project has to have or to be.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    pub component_story: ComponentStory,
    pub script: Script,
}

#[derive(Deserialize)]
pub struct Limits {
    pub functions: Functions,
    pub sizes: Sizes,
    pub files: Files,
}

pub static LIMITS: LazyLock<Limits> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../../shared/limits/limits.json")).expect("the limits"));

/// The project's own limit from the `thresholds` of its policy, else the default.
pub fn threshold(thresholds: &Value, name: &str, default: usize) -> usize {
    thresholds[name].as_f64().map_or(default, |limit| limit as usize)
}

#[derive(Debug, PartialEq)]
pub struct Filled {
    pub message: String,
    /// The way out alone.
    pub form: Option<String>,
}

/// The template with its values. One that is not given reads `undefined`, as JavaScript writes it.
pub fn fill(template: &str, values: &[(&str, &str)]) -> Filled {
    let mut message = String::new();
    let mut spans: Vec<String> = Vec::new();
    let mut span = None;
    let mut rest = template;
    while let Some(at) = rest.find(['{', '⟦', '⟧']) {
        message.push_str(&rest[..at]);
        let marker = rest[at..].chars().next().expect("a marker");
        rest = &rest[at + marker.len_utf8()..];
        match marker {
            '⟦' => span = Some(message.len()),
            '⟧' => spans.extend(span.take().map(|start| message[start..].to_string())),
            _ => {
                let (name, after) = rest.split_once('}').expect("a closed placeholder");
                let value = values.iter().find(|(known, _)| *known == name);
                message.push_str(value.map_or("undefined", |(_, value)| value));
                rest = after;
            }
        }
    }
    message.push_str(rest);
    Filled {
        message,
        form: (!spans.is_empty()).then(|| spans.join(" ")),
    }
}

/// `text` and then `next`, each a sentence of its own.
pub fn followed_by(text: &str, next: Option<&str>) -> String {
    match next {
        None => text.to_string(),
        Some(next) if text.ends_with('.') => format!("{text} {next}"),
        Some(next) => format!("{text}. {next}"),
    }
}

/// A value over its limit.
pub struct Over<'o> {
    pub path: &'o str,
    pub identity: String,
    /// What the value is compared with the base by.
    pub key: String,
    pub value: usize,
    pub limit: usize,
    pub text: &'o Text,
    /// The values of the text besides `value`, `limit` and `base`.
    pub values: &'o [(&'o str, &'o str)],
    /// What this language adds to the way out, and what to mind on it.
    pub advice: [Option<&'o str>; 2],
    /// The entry that would accept the finding.
    pub offered: Entry<'o>,
}

impl Over<'_> {
    pub fn row(self) -> Row {
        let (value, limit) = (self.value.to_string(), self.limit.to_string());
        let own = [("value", &*value), ("limit", &*limit), ("base", "{base}")];
        let values = [self.values, &own].concat();
        let filled = |template: &str| fill(template, &values);
        let offered = self.offered.sentence();
        let [way, mind] = self.advice;
        let (found, grew) = (filled(&self.text.found), filled(&self.text.grew));
        let message = followed_by(&followed_by(&found.message, way), mind);
        let ratchet = Ratchet {
            key: self.key,
            value: self.value,
            worse_message: followed_by(&grew.message, Some(&offered)),
            worse_allowed_form: grew.form,
            held_message: filled(&self.text.held).message,
            ..Ratchet::default()
        };
        let row = Row::enforceable(
            self.offered.rule,
            self.path,
            self.identity,
            followed_by(&message, Some(&offered)),
        );
        let form: Vec<&str> = found.form.as_deref().into_iter().chain(way).collect();
        let row = row.ratchet(ratchet);
        if form.is_empty() {
            row
        } else {
            row.allowed_form(form.join(" "))
        }
    }
}
