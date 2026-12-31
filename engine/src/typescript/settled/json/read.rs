//! A JSON text without comments as a tree that keeps the texts as written.
use regex::Regex;
use std::sync::LazyLock;

/// Deeper files are Prettier's to judge, so that printing them here cannot overflow the stack.
const DEEPEST: usize = 200;

static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[{}\[\]]|"(?:[^"\\]|\\.)*"(?:\s*:)?|[^\s{}\[\],:"]+"#).expect("a pattern"));
static BLANK_LINE_AFTER_COMMA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*,[^\S\n]*\n[^\S\n]*\n").expect("a pattern"));
static LINE_BREAK_AHEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\S\n]*\n").expect("a pattern"));
static PLAIN_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?(?:0|[1-9]\d*)(?:\.\d*[1-9])?$").expect("a pattern"));

pub enum Value {
    Number(String),
    Word(String),
    Group(Group),
}

pub struct Entry {
    /// The key as written, with its colon and a space; empty in an array.
    pub key: String,
    pub value: Value,
    pub blank_after: bool,
}

pub struct Group {
    pub is_object: bool,
    pub entries: Vec<Entry>,
    pub breaks: bool,
    /// The group on one line.
    pub line: String,
}

impl Value {
    /// The value on one line.
    pub fn line(&self) -> &str {
        match self {
            Value::Number(text) | Value::Word(text) => text,
            Value::Group(group) => &group.line,
        }
    }
}

struct Open {
    is_object: bool,
    starts_on_next_line: bool,
    entries: Vec<Entry>,
    key: String,
}

fn long_group_kind(entry: &Entry) -> Option<bool> {
    match &entry.value {
        Value::Group(group) if group.entries.len() >= 2 => Some(group.is_object),
        _ => None,
    }
}

fn breaks(open: &Open) -> bool {
    let entries = &open.entries;
    if entries
        .iter()
        .any(|entry| matches!(&entry.value, Value::Group(group) if group.breaks))
    {
        return true;
    }
    if open.is_object {
        return !entries.is_empty() && (open.starts_on_next_line || entries.iter().any(|entry| entry.blank_after));
    }
    let first = entries.first().and_then(long_group_kind);
    entries.len() >= 2 && first.is_some() && entries.iter().all(|entry| long_group_kind(entry) == first)
}

fn one_line(open: &Open) -> String {
    let inside: Vec<String> = open
        .entries
        .iter()
        .map(|entry| format!("{}{}", entry.key, entry.value.line()))
        .collect();
    let inside = inside.join(", ");
    match (open.is_object, open.entries.is_empty()) {
        (false, _) => format!("[{inside}]"),
        (true, true) => "{}".to_string(),
        (true, false) => format!("{{ {inside} }}"),
    }
}

fn plain(text: &str) -> Option<Value> {
    if !text.starts_with(|first: char| first == '-' || first.is_ascii_digit()) {
        return Some(Value::Word(text.to_string()));
    }
    PLAIN_NUMBER.is_match(text).then(|| Value::Number(text.to_string()))
}

/// The value of a text; nothing when it is not JSON, is nested too deeply or writes a number in another way.
pub fn value(text: &str) -> Option<Value> {
    serde_json::from_str::<&serde_json::value::RawValue>(text).ok()?;
    let mut open = vec![Open {
        is_object: false,
        starts_on_next_line: false,
        entries: Vec::new(),
        key: String::new(),
    }];
    for token in TOKEN.find_iter(text) {
        let part = token.as_str();
        let rest = &text[token.end()..];
        if part == "{" || part == "[" {
            if open.len() > DEEPEST {
                return None;
            }
            open.push(Open {
                is_object: part == "{",
                starts_on_next_line: LINE_BREAK_AHEAD.is_match(rest),
                entries: Vec::new(),
                key: String::new(),
            });
        } else if part.ends_with(':') {
            open.last_mut()?.key = format!("{}: ", &part[..=part.rfind('"')?]);
        } else {
            let value = if part == "}" || part == "]" {
                let closed = open.pop()?;
                let (breaks, line) = (breaks(&closed), one_line(&closed));
                Value::Group(Group {
                    is_object: closed.is_object,
                    entries: closed.entries,
                    breaks,
                    line,
                })
            } else {
                plain(part)?
            };
            let parent = open.last_mut()?;
            let key = std::mem::take(&mut parent.key);
            let blank_after = BLANK_LINE_AFTER_COMMA.is_match(rest);
            parent.entries.push(Entry {
                key,
                value,
                blank_after,
            });
        }
    }
    open.pop()?.entries.pop().map(|entry| entry.value)
}
