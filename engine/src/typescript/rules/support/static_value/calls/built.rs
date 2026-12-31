//! The objects eslint-utils builds from static arguments: `new RegExp(pattern, flags)`, `new Set(items)` and
//! `new Map(entries)`.
use super::super::Js;
use super::super::coerce::{primitive, strictly_equal, string_of};
use super::unsure;
use crate::typescript::rules::regexp::source::values::regex_parts;
use crate::typescript::rules::regexp::{MAX_NESTING, ast, nesting, runtime_dependent};

const FLAGS: &str = "dgimsuvy";
const LINE_ENDS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

fn optional(value: Option<&Js>) -> Option<&Js> {
    value.filter(|value| **value != Js::Undefined)
}

/// The `source` of a regular expression built from `pattern`: a `/` outside a class is escaped.
fn source_of(pattern: &str) -> String {
    if pattern.is_empty() {
        return "(?:)".to_string();
    }
    let mut source = String::with_capacity(pattern.len());
    let (mut escaped, mut in_class) = (false, false);
    for character in pattern.chars() {
        match character {
            _ if escaped => {}
            '[' => in_class = true,
            ']' => in_class = false,
            '/' if !in_class => source.push('\\'),
            _ => {}
        }
        escaped = character == '\\' && !escaped;
        source.push(character);
    }
    source
}

/// `new RegExp(pattern, flags)`: none where the flags are wrong and building it throws, and marked unsure where the
/// engine's parser refuses the pattern, or only some runtimes accept it.
pub fn regexp(arguments: &[Js]) -> Option<Js> {
    let text = |value: &Js| string_of(&primitive(value)?);
    let (pattern, own) = match optional(arguments.first()) {
        None => (String::new(), String::new()),
        Some(Js::Regex(raw)) => regex_parts(raw).map(|(source, flags)| (source.to_string(), flags.to_string()))?,
        Some(value) => (text(value)?, String::new()),
    };
    let flags = match optional(arguments.get(1)) {
        None => own,
        Some(value) => text(value)?,
    };
    let sorted: String = FLAGS.chars().filter(|flag| flags.contains(*flag)).collect();
    let (unicode, sets) = (flags.contains('u'), flags.contains('v'));
    if sorted.len() != flags.len() || (unicode && sets) {
        return None;
    }
    let is_plain = !pattern.contains(LINE_ENDS) && !runtime_dependent(&pattern);
    let parses = is_plain && nesting(&pattern, sets) <= MAX_NESTING && ast::parse(&pattern, unicode, sets).is_some();
    if !parses {
        return unsure();
    }
    Some(Js::Regex(format!("/{}/{sorted}", source_of(&pattern))))
}

/// The entries of a map as `[key, value]` arrays.
pub fn pairs(entries: Vec<(Js, Js)>) -> impl Iterator<Item = Js> {
    entries.into_iter().map(|(key, value)| Js::Array(vec![key, value]))
}

/// Whether two primitive keys of a set or map are the same one.
fn same_key(one: &Js, other: &Js) -> bool {
    let is_nan = |value: &Js| matches!(value, Js::Num(number) if number.is_nan());
    strictly_equal(one, other) == Some(true) || (is_nan(one) && is_nan(other))
}

/// A key as it is; none, marked unsure, for an object, whose identity is not tracked.
fn key(value: Js) -> Option<Js> {
    match value {
        Js::Undefined | Js::Null | Js::Bool(_) | Js::Num(_) | Js::Str(_) => Some(value),
        _ => unsure(),
    }
}

/// `new Set(items)`.
pub fn set(arguments: &[Js]) -> Option<Js> {
    let items = match arguments.first() {
        None | Some(Js::Undefined | Js::Null) => Vec::new(),
        Some(Js::Array(items) | Js::Set(items) | Js::Iterator(items)) => items.clone(),
        Some(Js::Str(text)) => text.chars().map(|character| Js::Str(character.to_string())).collect(),
        Some(Js::Map(_)) => return unsure(),
        Some(_) => return None,
    };
    let mut kept: Vec<Js> = Vec::new();
    for item in items {
        let item = key(item)?;
        if !kept.iter().any(|other| same_key(&item, other)) {
            kept.push(item);
        }
    }
    Some(Js::Set(kept))
}

/// `new Map(entries)`: a key given twice keeps its first place and its last value.
pub fn map(arguments: &[Js]) -> Option<Js> {
    let entries = match arguments.first() {
        None | Some(Js::Undefined | Js::Null) => Vec::new(),
        Some(Js::Map(entries)) => entries.clone(),
        Some(Js::Array(items) | Js::Iterator(items)) => {
            let entry = |item: &Js| match item {
                Js::Array(pair) => {
                    let at = |index: usize| pair.get(index).cloned().unwrap_or(Js::Undefined);
                    Some((at(0), at(1)))
                }
                Js::Undefined | Js::Null | Js::Bool(_) | Js::Num(_) | Js::Str(_) => None,
                _ => unsure(),
            };
            items.iter().map(entry).collect::<Option<Vec<_>>>()?
        }
        Some(_) => return unsure(),
    };
    let mut kept: Vec<(Js, Js)> = Vec::new();
    for (name, value) in entries {
        let name = key(name)?;
        match kept.iter_mut().find(|(other, _)| same_key(&name, other)) {
            Some(known) => known.1 = value,
            None => kept.push((name, value)),
        }
    }
    Some(Js::Map(kept))
}
