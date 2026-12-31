//! `MutatingMethodInDomain`: a domain function that changes a collection, a date or a bit set it was given.
use super::source::{At, Source, Span, is_dot};
use super::{Main, Row, row};
use crate::java::tokens::{Kind, Token};
use regex::Regex;
use rustc_hash::FxHashMap;
use serde_json::json;
use std::sync::LazyLock;

const COLLECTION_CHANGES: [&str; 30] = [
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "remove",
    "removeAll",
    "removeIf",
    "removeFirst",
    "removeLast",
    "retainAll",
    "clear",
    "sort",
    "replaceAll",
    "set",
    "push",
    "pop",
    "poll",
    "pollFirst",
    "pollLast",
    "offer",
    "offerFirst",
    "offerLast",
    "put",
    "putAll",
    "putIfAbsent",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "merge",
    "replace",
];
const KOTLIN_CHANGES: [&str; 11] = [
    "removeAt",
    "sortBy",
    "sortByDescending",
    "sortWith",
    "sortDescending",
    "reverse",
    "shuffle",
    "fill",
    "getOrPut",
    "plusAssign",
    "minusAssign",
];
const DATE_CHANGES: [&str; 14] = [
    "setTime",
    "setYear",
    "setMonth",
    "setDate",
    "setHours",
    "setMinutes",
    "setSeconds",
    "set",
    "add",
    "roll",
    "setTimeInMillis",
    "setTimeZone",
    "setLenient",
    "clear",
];
const BIT_CHANGES: [&str; 7] = ["set", "clear", "flip", "and", "or", "xor", "andNot"];

static PACKAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?mR)^[\s\u{FEFF}]*package[\s\u{FEFF}]+([0-9A-Za-z_.]+)[\s\u{FEFF}]*(?:;|$)").expect("pattern")
});

struct Given<'a> {
    name: &'a str,
    type_name: &'a str,
    kind: &'static str,
}

fn is_domain(text: &str) -> bool {
    let Some(found) = PACKAGE.captures(text).filter(|_| text.contains("domain")) else {
        return false;
    };
    let parts = || found[1].split('.');
    parts().any(|part| part == "domain")
        && !parts().any(|part| matches!(part, "adapter" | "adapters" | "infrastructure" | "infra"))
}

fn kind_of(type_name: &str) -> Option<&'static str> {
    Some(match type_name {
        "List" | "ArrayList" | "LinkedList" | "Vector" | "Stack" | "MutableList" => "list",
        "Collection" | "MutableCollection" | "Queue" | "Deque" | "ArrayDeque" | "PriorityQueue" => "queue",
        "Set" | "HashSet" | "LinkedHashSet" | "TreeSet" | "SortedSet" | "NavigableSet" | "MutableSet" => "set",
        "Map" | "HashMap" | "LinkedHashMap" | "TreeMap" | "SortedMap" | "NavigableMap" | "ConcurrentMap"
        | "MutableMap" => "map",
        "Date" | "Calendar" | "GregorianCalendar" => "date",
        "BitSet" => "bitset",
        _ => return None,
    })
}

fn changes(kind: &str, method: &str) -> bool {
    match kind {
        "date" => DATE_CHANGES.contains(&method),
        "bitset" => BIT_CHANGES.contains(&method),
        _ => COLLECTION_CHANGES.contains(&method) || (kind != "queue" && KOTLIN_CHANGES.contains(&method)),
    }
}

/// The first name of a type that no `.` follows, its annotations and modifiers aside.
fn type_in<'a>(source: &Source<'a>, span: Span) -> Option<&'a str> {
    let is_kept = |index: &At| {
        let annotates = *index > span.from && source.text(index - 1) == "@";
        !annotates && !matches!(source.text(*index), "@" | "final" | "val" | "vararg")
    };
    let kept: Vec<Token<'a>> = (span.from..span.to)
        .filter(is_kept)
        .filter_map(|index| source.token(index))
        .collect();
    let names = (0..kept.len()).filter(|at| kept[*at].kind == Kind::Identifier);
    names
        .into_iter()
        .find(|at| kept.get(at + 1).is_none_or(|next| next.text != "."))
        .map(|at| kept[at].text)
}

fn given_by<'a>(source: &Source<'a>, part: Span) -> Option<Given<'a>> {
    let (name, declared) = if source.kotlin {
        let colon = (part.from..part.to).find(|index| source.text(*index) == ":")?;
        ((colon > part.from).then_some(colon - 1)?, Span::new(colon + 1, part.to))
    } else {
        ((part.from..part.to).rev().find(|index| source.is_name(*index))?, part)
    };
    let type_name = type_in(source, declared)?;
    Some(Given {
        name: source.text(name),
        type_name,
        kind: kind_of(type_name)?,
    })
}

fn is_assigned(source: &Source, body: Span, name: &str) -> bool {
    (body.from..body.to)
        .any(|index| source.text(index) == name && source.text(index + 1) == "=" && !is_dot(source.text(index - 1)))
}

fn is_called(source: &Source, index: At) -> bool {
    let next = source.text(index + 1);
    next == "(" || (source.kotlin && next == "{")
}

fn frame_rows(main: &Main, number: usize) -> Vec<Row> {
    let source = &main.source;
    let frame = &source.frames[number];
    let list = Span::new(frame.open + 1, source.partner(frame.open));
    let given: FxHashMap<&str, Given> = source
        .split(list)
        .into_iter()
        .filter_map(|part| given_by(source, part))
        .filter(|given| !is_assigned(source, frame.body, given.name))
        .map(|given| (given.name, given))
        .collect();
    if given.is_empty() {
        return Vec::new();
    }
    (frame.body.from..frame.body.to)
        .filter_map(|index| {
            let method = source.text(index);
            let on_given = is_dot(source.text(index - 1))
                && !is_dot(source.text(index - 3))
                && source.is_name(index)
                && is_called(source, index)
                && source.frame_at(index) == Some(number);
            let given = given.get(source.text(index - 2)).filter(|_| on_given)?;
            changes(given.kind, method).then(|| {
                let data = json!({
                    "name": given.name,
                    "type": given.type_name,
                    "kind": given.kind,
                    "method": method,
                });
                row(main.display, source.line(index), data)
            })
        })
        .collect()
}

pub fn rows(main: &Main) -> Vec<Row> {
    if !is_domain(main.text) {
        return Vec::new();
    }
    (0..main.source.frames.len())
        .flat_map(|number| frame_rows(main, number))
        .collect()
}
