//! How the serde rules read `#[derive(..)]` and `#[serde(..)]`: every attribute of an item, a
//! variant or a field merged into one `Attributes`, so a rule asks for `default` once however many
//! lines wrote it, and a `#[cfg_attr(feature = "..", serde(..))]` counts as written.
use crate::rust::rules::support::{View, attributes};

/// One entry of an attribute list: `default`, `rename = "id"` or `rename(deserialize = "id")`.
pub struct Entry {
    pub key: String,
    /// The value after `=`, with the quotes of a string taken off.
    pub value: Option<String>,
    /// The entries inside `(..)`.
    pub inner: Vec<Entry>,
}

/// The `#[derive(..)]` names (last path part) and the `#[serde(..)]` entries of one item, variant
/// or field.
#[derive(Default)]
pub struct Attributes {
    derives: Vec<String>,
    serde: Vec<Entry>,
}

impl Attributes {
    /// The attributes written right before a node, merged.
    pub fn of(view: &View, node: u32) -> Attributes {
        let mut found = Attributes::default();
        for text in attributes(view, node) {
            let inner = text.strip_prefix("#[").and_then(|text| text.strip_suffix(']'));
            found.add(entries(inner.unwrap_or_default()));
        }
        found
    }

    fn add(&mut self, entries: Vec<Entry>) {
        for entry in entries {
            match entry.key.as_str() {
                "derive" => {
                    let names = entry.inner.iter().map(|name| last(&name.key).to_string());
                    self.derives.extend(names);
                }
                "serde" => self.serde.extend(entry.inner),
                "cfg_attr" => self.add(entry.inner.into_iter().skip(1).collect()),
                _ => {}
            }
        }
    }

    /// Whether `#[derive(..)]` names the trait, as `Deserialize` or `serde::Deserialize`.
    pub fn derives(&self, name: &str) -> bool {
        self.derives.iter().any(|derived| derived == name)
    }

    /// Whether a `#[serde(..)]` entry has the key, with or without a value.
    pub fn has(&self, key: &str) -> bool {
        self.serde.iter().any(|entry| entry.key == key)
    }

    pub fn aliases(&self) -> impl Iterator<Item = &str> {
        self.serde
            .iter()
            .filter(|entry| entry.key == "alias")
            .filter_map(|entry| entry.value.as_deref())
    }

    /// The value of a `#[serde(..)]` entry as deserializing reads it: `key = ".."`, or the
    /// `deserialize` part of `key(serialize = "..", deserialize = "..")`.
    pub fn value(&self, key: &str) -> Option<&str> {
        let entry = self.serde.iter().find(|entry| entry.key == key)?;
        let split = entry.inner.iter().find(|inner| inner.key == "deserialize");
        entry
            .value
            .as_deref()
            .or_else(|| split.and_then(|inner| inner.value.as_deref()))
    }
}

/// The last part of a path: `Deserialize` of `serde::Deserialize`.
pub fn last(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

/// The characters of `text` outside string literals and parentheses, with their byte offsets; the
/// opening parenthesis of the outer level is kept, its closing one is not.
fn outer(text: &str) -> Vec<(usize, char)> {
    let mut found = Vec::new();
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for (at, character) in text.char_indices() {
        if quoted {
            quoted = escaped || character != '"';
            escaped = !escaped && character == '\\';
            continue;
        }
        if depth == 0 {
            found.push((at, character));
        }
        match character {
            '"' => quoted = true,
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    found
}

/// The entries of a comma-separated attribute list.
pub fn entries(text: &str) -> Vec<Entry> {
    let mut items = Vec::new();
    let mut start = 0;
    for (at, _) in outer(text).into_iter().filter(|(_, character)| *character == ',') {
        items.push(&text[start..at]);
        start = at + 1;
    }
    items.push(&text[start..]);
    items
        .into_iter()
        .filter(|item| !item.trim().is_empty())
        .map(entry)
        .collect()
}

fn entry(item: &str) -> Entry {
    let mark = outer(item)
        .into_iter()
        .find(|(_, character)| matches!(*character, '=' | '('));
    let key = |end: usize| item[..end].trim().to_string();
    match mark {
        Some((at, '=')) => {
            let value = item[at + 1..].trim();
            let unquoted = value.strip_prefix('"').and_then(|value| value.strip_suffix('"'));
            let value = Some(unquoted.unwrap_or(value).to_string());
            Entry {
                key: key(at),
                value,
                inner: Vec::new(),
            }
        }
        Some((at, _)) => {
            let close = item.rfind(')').filter(|close| *close > at).unwrap_or(item.len());
            Entry {
                key: key(at),
                value: None,
                inner: entries(&item[at + 1..close]),
            }
        }
        None => Entry {
            key: key(item.len()),
            value: None,
            inner: Vec::new(),
        },
    }
}
