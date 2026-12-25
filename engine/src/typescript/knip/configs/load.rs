//! knip's `load` for the config files read here: names ending in `rc` (YAML, then JSONC when that throws), `.yml` and
//! `.yaml` (YAML), other names without an extension (the text), `.json` (JSON, then JSONC on failure), `.jsonc` and
//! `.json5` (JSONC: `strip-json-comments` with trailing commas, then JSON). Every other kind, and every file this port
//! would read differently, answers `None`.
use super::yaml;
use serde_json::Value;
use std::path::Path;

pub fn load(path: &Path) -> Option<Value> {
    let name = path.file_name()?.to_str()?;
    let extension = name.rfind('.').filter(|&dot| dot > 0).map(|dot| &name[dot..]);
    let text = crate::engine::encoding::read_typescript(path).ok()?;
    if name.ends_with("rc") {
        return rc(&text);
    }
    match extension {
        Some(".yml" | ".yaml") => yaml::parse(&text),
        None if !path.components().any(|part| part.as_os_str() == "node_modules") => Some(Value::String(text)),
        Some(".json") => {
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            yaml::js_order(parse(text).or_else(|| parse(&strip_json_comments(text)))?)
        }
        Some(".jsonc" | ".json5") => yaml::js_order(parse(&strip_json_comments(&text))?),
        _ => None,
    }
}

/// A text that is valid JSON reads the same as YAML (or throws there and reads the same as JSONC); other texts are
/// read only where the YAML subset is sure.
fn rc(text: &str) -> Option<Value> {
    match parse(text) {
        Some(value) => yaml::js_order(value),
        None => yaml::parse(text),
    }
}

/// `JSON.parse`, where serde_json reads the text the same way: lone surrogate escapes, numbers out of range and
/// numbers with more than 15 digits (which serde_json may round otherwise) are refused.
fn parse(text: &str) -> Option<Value> {
    if has_long_number(text) {
        return None;
    }
    if text.contains("\\u") && has_lone_surrogate(text) {
        return None;
    }
    let value: Value = serde_json::from_str(text).ok()?;
    if has_non_finite(&value) { None } else { Some(value) }
}

fn has_lone_surrogate(text: &str) -> bool {
    text.match_indices("\\u").any(|(at, _)| {
        text.get(at + 2..at + 6)
            .and_then(|hex| u16::from_str_radix(hex, 16).ok())
            .is_some_and(|unit| (0xD800..=0xDFFF).contains(&unit))
    })
}

fn has_non_finite(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.as_f64().is_none_or(|n| !n.is_finite()),
        Value::Array(items) => items.iter().any(has_non_finite),
        Value::Object(fields) => fields.values().any(has_non_finite),
        _ => false,
    }
}

/// `stripJsonComments(text, { trailingCommas: true, whitespace: false })` of the `strip-json-comments` package.
pub fn strip_json_comments(text: &str) -> String {
    #[derive(PartialEq)]
    enum Comment {
        None,
        Single,
        Multi,
    }
    let chars: Vec<char> = text.chars().collect();
    let slice = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    let (mut inside_string, mut comment) = (false, Comment::None);
    let (mut offset, mut comma) = (0, None::<usize>);
    let (mut buffer, mut result) = (String::new(), String::new());
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        let next = chars.get(index + 1).copied();
        if comment == Comment::None && current == '"' && !is_escaped(&chars, index) {
            inside_string = !inside_string;
        }
        if inside_string {
            index += 1;
            continue;
        }
        let pair = |a: char, b: char| current == a && next == Some(b);
        if comment == Comment::None && pair('/', '/') {
            buffer += &slice(offset, index);
            offset = index;
            comment = Comment::Single;
            index += 1;
        } else if comment == Comment::Single && pair('\r', '\n') {
            index += 1;
            comment = Comment::None;
            offset = index;
            index += 1;
            continue;
        } else if comment == Comment::Single && current == '\n' {
            comment = Comment::None;
            offset = index;
        } else if comment == Comment::None && pair('/', '*') {
            buffer += &slice(offset, index);
            offset = index;
            comment = Comment::Multi;
            index += 2;
            continue;
        } else if comment == Comment::Multi && pair('*', '/') {
            index += 1;
            comment = Comment::None;
            offset = index + 1;
            index += 1;
            continue;
        } else if comment == Comment::None {
            if comma.is_some() {
                if current == '}' || current == ']' {
                    buffer += &slice(offset, index);
                    result += &buffer[buffer.char_indices().nth(1).map_or(buffer.len(), |(at, _)| at)..];
                    buffer.clear();
                    offset = index;
                    comma = None;
                } else if !matches!(current, ' ' | '\t' | '\r' | '\n') {
                    buffer += &slice(offset, index);
                    offset = index;
                    comma = None;
                }
            } else if current == ',' {
                result += &buffer;
                result += &slice(offset, index);
                buffer.clear();
                offset = index;
                comma = Some(index);
            }
        }
        index += 1;
    }
    let remaining = if comment == Comment::Single {
        String::new()
    } else {
        slice(offset, chars.len())
    };
    result + &buffer + &remaining
}

fn is_escaped(chars: &[char], quote: usize) -> bool {
    chars[..quote].iter().rev().take_while(|&&c| c == '\\').count() % 2 == 1
}

fn has_long_number(text: &str) -> bool {
    let mut digits = 0;
    for c in text.chars() {
        match c {
            '0'..='9' => digits += 1,
            '.' => {}
            _ => digits = 0,
        }
        if digits > 15 {
            return true;
        }
    }
    false
}
