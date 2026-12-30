//! The two layouts of a JSON value. Nothing where only Prettier or `JSON.stringify` can tell the result.
use super::read::{Entry, Group, Value};
use std::collections::HashSet;

const INDENT: &str = "  ";
/// Numbers with more digits than a double holds exactly are written in another way by `JSON.stringify`.
const EXACT_DIGITS: usize = 15;

/// The length in UTF-16 units, as JavaScript counts it.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Whether a text fits the room; nothing when that depends on how wide Prettier takes a character to be.
fn fits(text: &str, room: usize) -> Option<bool> {
    let ascii = text.bytes().filter(|byte| (b' '..=b'~').contains(byte)).count();
    if ascii > room {
        return Some(false);
    }
    (ascii + (length(text) - ascii) * 2 <= room).then_some(true)
}

fn filled_numbers(entries: &[Entry], indent: &str, width: usize) -> Option<String> {
    if entries.iter().any(|entry| entry.blank_after) {
        return None;
    }
    let mut lines = vec![String::new()];
    for (index, entry) in entries.iter().enumerate() {
        let comma = if index + 1 == entries.len() { "" } else { "," };
        let text = format!("{}{comma}", entry.value.line());
        let line = lines.last_mut()?;
        if line.is_empty() {
            *line = text;
        } else if indent.len() + line.len() + 1 + text.len() > width {
            lines.push(text);
        } else {
            line.push(' ');
            line.push_str(&text);
        }
    }
    let lines: Vec<String> = lines.iter().map(|line| format!("{indent}{line}")).collect();
    Some(format!("{}\n", lines.join("\n")))
}

fn is_number_list(group: &Group) -> bool {
    !group.is_object
        && group.entries.len() > 1
        && group
            .entries
            .iter()
            .all(|entry| matches!(entry.value, Value::Number(_)))
}

fn brackets(group: &Group) -> (char, char) {
    if group.is_object { ('{', '}') } else { ('[', ']') }
}

/// A value that starts at `column` of a line indented by `indent`.
fn laid_out(value: &Value, indent: &str, column: usize, width: usize) -> Option<String> {
    let Value::Group(group) = value else {
        return Some(value.line().to_string());
    };
    if group.entries.is_empty() || !group.breaks && fits(&group.line, width.saturating_sub(column))? {
        return Some(group.line.clone());
    }
    let inner = format!("{indent}{INDENT}");
    let (open, close) = brackets(group);
    if is_number_list(group) {
        let numbers = filled_numbers(&group.entries, &inner, width)?;
        return Some(format!("[\n{numbers}{indent}]"));
    }
    let mut text = format!("{open}\n");
    for (index, entry) in group.entries.iter().enumerate() {
        let is_last = index + 1 == group.entries.len();
        let column = inner.len() + length(&entry.key) + usize::from(!is_last);
        let value = laid_out(&entry.value, &inner, column, width)?;
        let separator = match (is_last, entry.blank_after) {
            (true, _) => "\n",
            (false, true) => ",\n\n",
            (false, false) => ",\n",
        };
        text.extend([&inner, &entry.key, &value, separator]);
    }
    text.push_str(indent);
    text.push(close);
    Some(text)
}

pub fn prettier(value: &Value, width: usize) -> Option<String> {
    laid_out(value, "", 0, width)
}

/// A string as written when `JSON.stringify` writes it that way too.
fn is_canonical_string(written: &str) -> bool {
    serde_json::from_str::<String>(written)
        .ok()
        .and_then(|read| serde_json::to_string(&read).ok())
        .is_some_and(|again| again == written)
}

fn is_canonical(value: &Value) -> bool {
    match value {
        Value::Number(text) => {
            text != "-0"
                && text.bytes().filter(u8::is_ascii_digit).count() <= EXACT_DIGITS
                && !text.contains("0.000000")
        }
        Value::Word(text) => !text.starts_with('"') || is_canonical_string(text),
        Value::Group(_) => true,
    }
}

/// Keys that `JSON.stringify` writes where they stand: each once, and none that reads as an array index.
fn are_canonical_keys(entries: &[Entry]) -> bool {
    let mut seen = HashSet::new();
    entries.iter().all(|entry| {
        let key = entry.key.trim_end_matches(": ");
        let name = key.trim_matches('"');
        let is_index = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
        !is_index && is_canonical_string(key) && seen.insert(key)
    })
}

fn expanded(value: &Value, indent: &str) -> Option<String> {
    let Value::Group(group) = value else {
        return is_canonical(value).then(|| value.line().to_string());
    };
    if group.is_object && !are_canonical_keys(&group.entries) {
        return None;
    }
    let (open, close) = brackets(group);
    if group.entries.is_empty() {
        return Some(format!("{open}{close}"));
    }
    let inner = format!("{indent}{INDENT}");
    let entries: Option<Vec<String>> = group
        .entries
        .iter()
        .map(|entry| Some(format!("{inner}{}{}", entry.key, expanded(&entry.value, &inner)?)))
        .collect();
    Some(format!("{open}\n{}\n{indent}{close}", entries?.join(",\n")))
}

pub fn stringified(value: &Value) -> Option<String> {
    expanded(value, "")
}
