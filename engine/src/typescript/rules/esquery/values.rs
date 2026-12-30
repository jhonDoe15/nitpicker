//! esquery's `getPath` over the view: a dotted path read field by field, as JavaScript reads properties of oxlint's
//! nodes, with arrays, strings and the values a `Literal` holds as objects in JavaScript.
use crate::typescript::rules::support::static_value::{Js, less_than, string_of, type_of};
use crate::typescript::rules::support::view::{Node, Value, View};
use std::borrow::Cow;

#[derive(Clone)]
pub enum Got<'v> {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    BigInt(String),
    Regex(String),
    Node(Node<'v>),
    List(&'v View, &'v [Value]),
}

impl Got<'_> {
    pub fn is_nothing(&self) -> bool {
        matches!(self, Got::Null | Got::Undefined)
    }
}

/// The nodes under one of the node's visitor keys, added to `found`.
pub fn push_nodes<'v>(node: Node<'v>, key: &str, found: &mut Vec<Node<'v>>) {
    match node.get(key) {
        list @ Value::List(..) => {
            let items = node.view.items(list).iter();
            found.extend(items.filter_map(|item| typed(node.view, *item)));
        }
        value => found.extend(typed(node.view, value)),
    }
}

/// The node as oxlint's tree has it: oxlint leaves out `TSParenthesizedType`, holding the type inside in its place.
pub fn seen(node: Node<'_>) -> Node<'_> {
    match (node.is("TSParenthesizedType"), node.get("typeAnnotation")) {
        (true, Value::Node(inner)) => seen(node.view.at(inner)),
        _ => node,
    }
}

/// The parent in oxlint's tree, past any `TSParenthesizedType`.
pub fn seen_parent(node: Node<'_>) -> Option<Node<'_>> {
    let parent = node.parent()?;
    if parent.is("TSParenthesizedType") {
        seen_parent(parent)
    } else {
        Some(parent)
    }
}

pub fn typed(view: &View, value: Value) -> Option<Node<'_>> {
    match value {
        Value::Node(index) => Some(seen(view.at(index))).filter(|node| !node.kind().is_empty()),
        _ => None,
    }
}

pub fn of_value(view: &View, value: Value) -> Got<'_> {
    match value {
        Value::Null => Got::Null,
        Value::Bool(flag) => Got::Bool(flag),
        Value::Number(number) => Got::Num(number),
        Value::Text(..) => Got::Str(view.text(value).map_or_default(Cow::into_owned)),
        Value::Node(index) => Got::Node(seen(view.at(index))),
        Value::List(..) => Got::List(view, view.items(value)),
    }
}

fn literal_object(node: Node<'_>) -> Option<Got<'_>> {
    if !node.is("Literal") || node.get("value") != Value::Null {
        return None;
    }
    if let Some(digits) = node.text("bigint") {
        return Some(Got::BigInt(digits.into_owned()));
    }
    let regex = node.node("regex").or_else(|| match node.get("regex") {
        Value::Node(index) => Some(node.view.at(index)),
        _ => None,
    })?;
    if node.is_null_value() {
        return None;
    }
    Some(Got::Regex(format!(
        "/{}/{}",
        regex.text("pattern").unwrap_or_default(),
        regex.text("flags").unwrap_or_default()
    )))
}

/// `value[key]`.
pub fn step<'v>(value: &Got<'v>, key: &str) -> Got<'v> {
    match value {
        Got::Node(node) => match key {
            "parent" => seen_parent(*node).map_or(Got::Null, Got::Node),
            "hashbang" if node.is("Program") => Got::Undefined,
            "type" if !node.kind().is_empty() => Got::Str(node.kind().to_string()),
            "value" => literal_object(*node).unwrap_or_else(|| field(*node, key)),
            "cooked" if node.kind().is_empty() && node.has("raw") => template_text(*node),
            _ => field(*node, key),
        },
        Got::List(view, items) => match key {
            "length" => Got::Num(items.len() as f64),
            _ => index_of(key, items.len()).map_or(Got::Undefined, |at| of_value(view, items[at])),
        },
        Got::Str(text) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            match key {
                "length" => Got::Num(units.len() as f64),
                _ => index_of(key, units.len())
                    .map_or(Got::Undefined, |at| Got::Str(String::from_utf16_lossy(&units[at..=at]))),
            }
        }
        Got::Null => Got::Null,
        _ => Got::Undefined,
    }
}

fn field<'v>(node: Node<'v>, key: &str) -> Got<'v> {
    if node.has(key) {
        of_value(node.view, node.get(key))
    } else {
        Got::Undefined
    }
}

/// oxlint's tree has no cooked text for a template part with an escape that is not valid, and the text of every
/// other part, where the view keeps typescript-estree's reading.
fn template_text(value: Node<'_>) -> Got<'_> {
    let raw = value.text("raw").map_or_default(Cow::into_owned);
    if !valid_escapes(&raw) {
        return Got::Null;
    }
    match field(value, "cooked") {
        Got::Null => Got::Str(value.view.halves.scanned(&raw)),
        cooked => cooked,
    }
}

fn valid_escapes(raw: &str) -> bool {
    let units: Vec<char> = raw.chars().collect();
    let hex = |from: usize, count: usize| {
        units
            .get(from..from + count)
            .is_some_and(|digits| digits.iter().all(char::is_ascii_hexdigit))
    };
    let mut at = 0;
    while at < units.len() {
        if units[at] != '\\' {
            at += 1;
            continue;
        }
        let valid = match units.get(at + 1) {
            Some('0') => !units.get(at + 2).is_some_and(char::is_ascii_digit),
            Some('1'..='9') => false,
            Some('x') => hex(at + 2, 2),
            Some('u') if units.get(at + 2) == Some(&'{') => braced_code(&units[at + 3..]),
            Some('u') => hex(at + 2, 4),
            _ => true,
        };
        if !valid {
            return false;
        }
        at += 2;
    }
    true
}

fn braced_code(rest: &[char]) -> bool {
    let digits: Vec<char> = rest.iter().copied().take_while(char::is_ascii_hexdigit).collect();
    let value = digits.iter().try_fold(0u32, |value, digit| {
        value
            .checked_mul(16)
            .map(|value| value + digit.to_digit(16).unwrap_or(0))
    });
    !digits.is_empty() && rest.get(digits.len()) == Some(&'}') && value.is_some_and(|value| value <= 0x10_FFFF)
}

fn index_of(key: &str, len: usize) -> Option<usize> {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()));
    key.parse::<usize>().ok().filter(|at| canonical && *at < len)
}

/// `getPath(node, path)`.
pub fn get_path<'v>(node: Node<'v>, path: &[&str]) -> Got<'v> {
    let mut current = Got::Node(node);
    for key in path {
        if current.is_nothing() {
            return current;
        }
        current = step(&current, key);
    }
    current
}

pub fn to_js(value: &Got) -> Js {
    match value {
        Got::Undefined => Js::Undefined,
        Got::Null => Js::Null,
        Got::Bool(flag) => Js::Bool(*flag),
        Got::Num(number) => Js::Num(*number),
        Got::Str(text) | Got::BigInt(text) => Js::Str(text.clone()),
        Got::Regex(raw) => Js::Regex(raw.clone()),
        Got::Node(_) => Js::Object(Vec::new()),
        Got::List(view, items) => Js::Array(items.iter().map(|item| to_js(&of_value(view, *item))).collect()),
    }
}

/// `"".concat(value)`.
pub fn text_of(value: &Got) -> String {
    string_of(&to_js(value)).unwrap_or_default()
}

pub fn kind_of(value: &Got) -> &'static str {
    match value {
        Got::BigInt(_) => "bigint",
        other => type_of(&to_js(other)),
    }
}

/// `left < right` in JavaScript, false when either side converts to NaN.
pub fn below(left: &Js, right: &Js) -> bool {
    less_than(left, right).flatten().unwrap_or(false)
}

/// `left <= right` in JavaScript.
pub fn at_most(left: &Js, right: &Js) -> bool {
    less_than(right, left).flatten().is_some_and(|above| !above)
}
