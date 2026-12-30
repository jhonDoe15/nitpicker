//! Constant object literals read as tables: their keys, and whether the compiler checks that none is missing.
use super::groups::{Group, Groups, Item};
use super::words::string_text;
use crate::project::facts::Definition;
use crate::typescript::unicode::{is_letter, is_letter_or_number};

pub struct KeyTable<'m> {
    pub path: &'m str,
    pub name: String,
    pub line: usize,
    /// Each key once, as first written.
    pub keys: Vec<String>,
    /// Whether the type of the table names a missing key.
    pub checked: bool,
    /// Whether all values are of one kind.
    pub uniform: bool,
}

struct Entry<'g, 't> {
    key: Option<&'t str>,
    kind: &'static str,
    nested: Option<&'g Group<'t>>,
}

const FUNCTION: &str = "function";
const NAME: &str = "name";

fn is_name_key(text: &str) -> bool {
    let mut characters = text.chars();
    let starts = |first| matches!(first, '_' | '$') || is_letter(first);
    characters.next().is_some_and(starts)
        && characters.all(|next| matches!(next, '_' | '$' | '-') || is_letter_or_number(next))
}

fn key_text<'t>(item: Option<&&Item<'t>>) -> Option<&'t str> {
    let Some(Item::Token(token)) = item else { return None };
    Some(string_text(token).unwrap_or(token)).filter(|text| is_name_key(text))
}

fn value_kind(groups: &Groups, value: Option<&&Item>) -> &'static str {
    match value {
        None => NAME,
        Some(Item::Group(number)) => match groups.open_of(*number) {
            "(" => FUNCTION,
            "[" => "array",
            _ => "object",
        },
        Some(Item::Token(token)) if string_text(token).is_some() => "string",
        Some(Item::Token(token)) if token.starts_with(|first: char| first.is_ascii_digit()) => "number",
        Some(Item::Token("true" | "false")) => "boolean",
        Some(Item::Token("async" | "function")) => FUNCTION,
        Some(Item::Token(_)) => NAME,
    }
}

fn entry_of<'g, 't>(groups: &'g Groups<'t>, parts: &[&'g Item<'t>]) -> Entry<'g, 't> {
    let is_accessor = matches!(parts, [Item::Token("get" | "set" | "async" | "*"), Item::Token(_), ..]);
    let key = key_text(parts.get(usize::from(is_accessor)));
    let rest = &parts[1 + usize::from(is_accessor)..];
    if !matches!(rest.first(), Some(Item::Token(":"))) {
        let kind = if matches!(rest.first(), Some(Item::Group(_))) {
            FUNCTION
        } else {
            NAME
        };
        return Entry {
            key,
            kind,
            nested: None,
        };
    }
    Entry {
        key,
        kind: value_kind(groups, rest.get(1)),
        nested: groups.opened(rest.get(1).copied(), "{"),
    }
}

/// Whether `Record<K, ...>` has a key type narrower than any text, number or symbol.
fn has_narrow_key(tokens: &[&str]) -> bool {
    let key = tokens.split(|token| *token == ",").next().unwrap_or_default();
    !key.iter()
        .all(|token| matches!(*token, "string" | "number" | "symbol" | "PropertyKey" | "|"))
}

fn is_checked(tokens: &[&str]) -> bool {
    !tokens.contains(&"Partial")
        && tokens.iter().enumerate().any(|(index, token)| match *token {
            "Record" if tokens.get(index + 1) == Some(&"<") => has_narrow_key(&tokens[index + 2..]),
            "in" => index >= 2 && tokens[index - 2] == "[",
            _ => false,
        })
}

fn table<'m>(path: &'m str, part: &Definition, name: String, entries: &[Entry], checked: bool) -> Option<KeyTable<'m>> {
    let mut keys: Vec<String> = Vec::new();
    for entry in entries {
        let key = entry.key?;
        if !keys.iter().any(|known| known == key) {
            keys.push(key.to_string());
        }
    }
    Some(KeyTable {
        path,
        name,
        line: part.line,
        keys,
        checked,
        uniform: entries.iter().all(|entry| entry.kind == entries[0].kind),
    })
}

/// The object literal a constant is set to and the object literals directly inside it.
pub fn key_tables<'m>(path: &'m str, part: &Definition) -> Vec<KeyTable<'m>> {
    if part.kind != "const" {
        return Vec::new();
    }
    let groups = Groups::of(&part.tokens);
    let items = &groups.whole().items;
    let initializer = items.iter().enumerate().find_map(|(index, item)| {
        let is_last = matches!(items.get(index + 1), None | Some(Item::Token("satisfies" | "as")));
        groups.opened(Some(item), "{").filter(|_| is_last)
    });
    let Some(initializer) = initializer else {
        return Vec::new();
    };
    let after = part.tokens.get(initializer.end + 1..).unwrap_or_default();
    let around: Vec<&str> = part.tokens[..initializer.start]
        .iter()
        .chain(after)
        .map(String::as_str)
        .collect();
    let checked = is_checked(&around);
    let entries_of = |group| -> Vec<Entry> {
        let entries = groups.entries(group);
        entries.iter().map(|parts| entry_of(&groups, parts)).collect()
    };
    let outer = entries_of(initializer);
    let nested = outer.iter().filter_map(|entry| {
        let name = format!("{}.{}", part.name, entry.key?);
        table(path, part, name, &entries_of(entry.nested?), checked)
    });
    table(path, part, part.name.clone(), &outer, checked)
        .into_iter()
        .chain(nested)
        .collect()
}
