//! `CaseMismatchedLookup`: a lookup whose key and collection do not have the same case.
use super::affixes::boundaries::initializer;
use super::calls::{Call, literal_text, short};
use crate::java::review::source::{At, Source, Span};
use crate::java::review::{Row, row};
use crate::java::tokens::Kind;
use serde_json::json;

#[derive(Clone, Copy)]
enum Casing {
    Lower,
    Upper,
}

impl Casing {
    fn word(self) -> &'static str {
        match self {
            Casing::Lower => "lower",
            Casing::Upper => "upper",
        }
    }

    fn changes(self, text: &str) -> bool {
        text != match self {
            Casing::Lower => text.to_lowercase(),
            Casing::Upper => text.to_uppercase(),
        }
    }
}

/// The case that an expression is brought to, and what it is made of.
fn normalized_key(source: &Source, span: Span) -> Option<(Casing, Span)> {
    let close = span.to - 1;
    let open = source.partner(close);
    if source.text(close) != ")" || open <= 1 || source.text(open - 2) != "." {
        return None;
    }
    let casing = match source.text(open - 1) {
        "toLowerCase" | "toLocaleLowerCase" | "lowercase" => Casing::Lower,
        "toUpperCase" | "toLocaleUpperCase" | "uppercase" => Casing::Upper,
        _ => return None,
    };
    Some((casing, Span::new(span.from, open - 2)))
}

fn builds_collection(name: &str) -> bool {
    matches!(
        name,
        "Set" | "List" | "Arrays" | "of" | "asList" | "new" | "HashSet" | "ArrayList" | "LinkedHashSet" | "TreeSet"
    )
}

/// The strings of a collection that is made of nothing else.
fn literal_elements<'a>(source: &Source<'a>, span: Span) -> Option<Vec<Option<&'a str>>> {
    let qualifier = Span::new(span.from, span.to.min(span.from + 4));
    let qualified = source.joined(qualifier) == "java.util.";
    let from = if qualified { qualifier.to } else { span.from };
    let mut strings = Vec::new();
    for token in source.slice(Span::new(from, span.to)) {
        if token.kind == Kind::String {
            strings.push(literal_text(Some(*token)));
        } else if !(token.kind == Kind::Identifier && builds_collection(token.text)) && !"(),.<>?".contains(token.text)
        {
            return None;
        }
    }
    (!strings.is_empty()).then_some(strings)
}

/// Whether a collection is a copy of a parameter of the method that holds `at`.
fn copies_parameter(source: &Source, span: Span, at: At) -> bool {
    let (Some(open), Some(frame)) = (
        (span.from..span.to).find(|index| source.text(*index) == "("),
        source.frame_at(at),
    ) else {
        return false;
    };
    let callee = (span.from..open).rev().find(|index| source.is_name(*index));
    let copies = callee.is_some_and(|callee| {
        matches!(
            source.text(callee),
            "HashSet" | "ArrayList" | "LinkedHashSet" | "asList" | "copyOf"
        )
    });
    copies
        && matches!(
            source.split(Span::new(open + 1, source.partner(open)))[..],
            [only] if only.len() == 1 && source.frames[frame].has_param(source.text(only.from))
        )
}

/// What the variable that a method is called on starts with. A `this.` never means a local variable.
fn receiver_initializer(source: &Source, receiver: Span) -> Option<Span> {
    let own = source.text(receiver.from) == "this" && source.text(receiver.from + 1) == ".";
    let at = if own { receiver.from + 2 } else { receiver.from };
    if receiver.to - at != 1 {
        return None;
    }
    let value = initializer(source, source.text(at))?;
    let local = own && source.frame_at(value.from).is_some();
    (!local).then_some(value)
}

fn holds_original(source: &Source, call: &Call, receiver: Span, casing: Casing) -> bool {
    let Some(value) = receiver_initializer(source, receiver) else {
        return false;
    };
    match literal_elements(source, value) {
        Some(elements) => elements.into_iter().flatten().any(|text| casing.changes(text)),
        None => copies_parameter(source, value, call.index),
    }
}

/// The case in which the same collection is filled with the same key.
fn filled_casing(source: &Source, calls: &[Call], call: &Call, (receiver, key): (Span, Span)) -> Option<Casing> {
    let frame = source.frame_at(call.index);
    let collection = source.joined(receiver);
    let key = source.text(key.from);
    calls.iter().find_map(|other| {
        let filled = other.receiver.filter(|_| matches!(other.name, "add" | "put" | "set"))?;
        let (casing, inner) = normalized_key(source, *other.arguments.first()?)?;
        let same = source.joined(inner) == key
            && source.joined(filled) == collection
            && (collection.starts_with("this.") || source.frame_at(other.index) == frame);
        same.then_some(casing)
    })
}

fn is_lookup(name: &str) -> bool {
    matches!(name, "contains" | "get" | "containsKey" | "indexOf" | "remove")
}

pub fn rows(display: &str, source: &Source, calls: &[Call]) -> Vec<Row> {
    let lookups = calls.iter().filter(|call| is_lookup(call.name));
    let found = lookups.filter_map(|call| {
        let (receiver, key) = call.single()?;
        let (kind, casing, looked_up) = if let Some((casing, _)) = normalized_key(source, key) {
            holds_original(source, call, receiver, casing).then_some(("original", casing, ""))
        } else {
            let plain = key.len() == 1 && source.is_name(key.from);
            let casing = plain.then(|| filled_casing(source, calls, call, (receiver, key)))?;
            casing.map(|casing| ("raw", casing, source.text(key.from)))
        }?;
        let collection = short(&source.joined(receiver));
        let data = json!({
            "name": call.name,
            "key": format!("{collection}:{}", call.name),
            "kind": kind,
            "casing": casing.word(),
            "collection": collection,
            "lookedUp": looked_up,
        });
        Some(row(display, call.line, data))
    });
    found.collect()
}
