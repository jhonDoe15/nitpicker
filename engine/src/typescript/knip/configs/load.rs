//! knip's `load` for the config files read here: `.json` (JSON, then JSONC on failure), `.jsonc` and `.json5`
//! (JSONC: `strip-json-comments` with trailing commas, then JSON). Every other kind, and every file this port would
//! parse differently from `JSON.parse`, answers `None`.
use serde_json::Value;
use std::path::Path;

pub fn load(path: &Path) -> Option<Value> {
    let name = path.file_name()?.to_str()?;
    if name.ends_with("rc") {
        return None;
    }
    let extension = name.rfind('.').filter(|&dot| dot > 0).map(|dot| &name[dot..]);
    let text = std::fs::read_to_string(path).ok()?;
    match extension {
        Some(".json") => {
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            parse(text).or_else(|| parse(&strip_json_comments(text)))
        }
        Some(".jsonc" | ".json5") => parse(&strip_json_comments(&text)),
        _ => None,
    }
}

/// `JSON.parse`, where serde_json reads the text the same way: lone surrogate escapes and numbers out of range are
/// refused.
fn parse(text: &str) -> Option<Value> {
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
    let remaining = if comment == Comment::Single { String::new() } else { slice(offset, chars.len()) };
    result + &buffer + &remaining
}

fn is_escaped(chars: &[char], quote: usize) -> bool {
    chars[..quote].iter().rev().take_while(|&&c| c == '\\').count() % 2 == 1
}
