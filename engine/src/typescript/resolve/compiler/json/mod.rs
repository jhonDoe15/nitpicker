//! JSON read as the TypeScript compiler reads a config file. Strict JSON has one meaning, so serde reads it. Anything
//! else goes to the compiler's own parser: comments and trailing commas are fine, and past a syntax error it keeps what
//! it can still read.
mod strict;
#[cfg(test)]
mod tests;

pub use strict::object;
use tsrs_tsoptions::{CompilerOptionsValue, tsconfigparsing};

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        if let Json::Text(text) = self { Some(text) } else { None }
    }

    /// The keys in the order JavaScript gives them: array-index keys ascending first, then the rest as written.
    pub fn keys(&self) -> Vec<&str> {
        let Json::Object(entries) = self else { return Vec::new() };
        let mut indexes: Vec<(u32, &str)> = entries
            .iter()
            .filter_map(|(key, _)| index_key(key).map(|index| (index, key.as_str())))
            .collect();
        indexes.sort_unstable();
        let rest = entries
            .iter()
            .map(|(key, _)| key.as_str())
            .filter(|key| index_key(key).is_none());
        indexes.into_iter().map(|(_, key)| key).chain(rest).collect()
    }

    /// Whether JavaScript reads it as an object: an object or a list.
    pub fn is_object_like(&self) -> bool {
        matches!(self, Json::Object(_) | Json::List(_))
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Json::Undefined | Json::Null => false,
            Json::Bool(value) => *value,
            Json::Number(value) => *value != 0.0 && !value.is_nan(),
            Json::Text(text) => !text.is_empty(),
            Json::List(_) | Json::Object(_) => true,
        }
    }
}

fn index_key(key: &str) -> Option<u32> {
    let canonical =
        key == "0" || (!key.starts_with('0') && !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit()));
    canonical
        .then(|| key.parse::<u32>().ok().filter(|index| *index < u32::MAX))
        .flatten()
}

pub fn insert(entries: &mut Vec<(String, Json)>, key: String, value: Json) {
    match entries.iter_mut().find(|(name, _)| *name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key, value)),
    }
}

/// The compiler tells its parser by the name of a file that it holds JSON.
const CONFIG_NAME: &str = "/tsconfig.json";

/// What this parser says beyond a syntax error about a config that TypeScript 6 takes: single quotes, a value that is
/// no JSON.
const NO_JSON_VALUE: [i32; 2] = [1327, 1328];

/// What the compiler keeps of a text, whether its parser met a syntax error, and whether anything in it is no JSON
/// value, a syntax error or not.
pub struct Read {
    pub value: Json,
    pub broken: bool,
    has_errors: bool,
}

fn converted(value: CompilerOptionsValue) -> Json {
    match value {
        CompilerOptionsValue::Bool(flag) => Json::Bool(flag),
        CompilerOptionsValue::Float(number) => Json::Number(number),
        CompilerOptionsValue::String(text) => Json::Text(text),
        CompilerOptionsValue::Array(items) => Json::List(items.into_iter().map(converted).collect()),
        CompilerOptionsValue::Object(entries) => Json::Object(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), converted(value.clone())))
                .collect(),
        ),
        CompilerOptionsValue::NilArray => Json::List(Vec::new()),
        CompilerOptionsValue::EmptyStruct => Json::Object(Vec::new()),
        _ => Json::Null,
    }
}

pub fn read(text: &str) -> Read {
    if let Some(value) = object(text) {
        return Read {
            value,
            broken: false,
            has_errors: false,
        };
    }
    let parsed = tsconfigparsing::new_tsconfig_source_file_from_file_path(CONFIG_NAME, Default::default(), text);
    let (value, errors) = tsconfigparsing::parse_config_file_text_to_json(CONFIG_NAME, Default::default(), text);
    Read {
        value: converted(value),
        broken: (parsed.source_file.diagnostics().iter()).any(|problem| !NO_JSON_VALUE.contains(&problem.code())),
        has_errors: !errors.is_empty(),
    }
}

/// A `package.json` as the compiler reads it: one with an error counts as empty.
pub fn package(text: &str) -> Json {
    let found = read(text);
    if found.has_errors {
        Json::Object(Vec::new())
    } else {
        found.value
    }
}
