use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const WIDE: &[&str] = &["u32", "u64", "i32", "i64"];

const ORDERS: &[&str] = &["BigEndian", "LittleEndian", "NetworkEndian", "BE", "LE"];

const FROM_BYTES: &[&str] = &["from_be_bytes", "from_le_bytes", "from_ne_bytes"];

pub const DEPTH: usize = 12;

const NARROW: &[&str] = &["u8", "u16", "i8", "i16"];

const CARRIES: &[&str] = &[
    "unwrap",
    "expect",
    "try_into",
    "into",
    "ok_or",
    "ok_or_else",
    "map_err",
    "context",
    "checked_add",
    "checked_sub",
    "checked_mul",
    "saturating_add",
    "saturating_sub",
    "saturating_mul",
];

const BUILDING: &[&str] = &["vec", "format", "matches", "concat", "stringify", "env", "include_str"];

#[derive(Default)]
pub struct Tainted {
    pub source: String,
    pub held: Vec<u32>,
    pub subtracted: Option<u32>,
}

fn read_name(name: &str, prefixes: &[&str]) -> bool {
    let plain = name
        .strip_suffix("_le")
        .or_else(|| name.strip_suffix("_be"))
        .unwrap_or(name);
    prefixes
        .iter()
        .any(|prefix| plain.strip_prefix(prefix).is_some_and(|width| WIDE.contains(&width)))
}

fn source(view: &View, call: u32) -> Option<String> {
    let name = callee(view, call)?;
    let function = view.field(call, "function")?;
    let given = arguments(view, call);
    if receiver(view, call).is_some() {
        let read = given.is_empty() && (read_name(name, &["read_"]) || read_name(name, &["get_"]));
        return read.then(|| name.to_string());
    }
    let mut path: Vec<&str> = view
        .text(function)
        .split("::")
        .map(|part| part.split('<').next().unwrap_or_default())
        .collect();
    path.retain(|part| !part.is_empty());
    let owner = path.iter().rev().nth(1).map_or("", |owner| owner.trim_end_matches('>'));
    let padded = given.first().is_some_and(|array| {
        view.kind(*array) == "array_expression" && view.children(*array).iter().any(|byte| view.text(*byte) == "0")
    });
    let integer = !padded && (WIDE.contains(&owner) || owner == "usize");
    let decoded = integer && (FROM_BYTES.contains(&name) || name == "decode") && given.len() == 1;
    let ordered = ORDERS.contains(&owner) && read_name(name, &["read_"]);
    (decoded || ordered).then(|| format!("{owner}::{name}"))
}

pub fn tainted(view: &View, bindings: &Bindings, node: u32, depth: usize) -> Option<Tainted> {
    let depth = depth.checked_sub(1)?;
    let inner = |at: u32| tainted(view, bindings, at, depth);
    let first = view.children(node).first().copied();
    match view.kind(node) {
        "try_expression" | "await_expression" | "parenthesized_expression" => inner(first?),
        "type_cast_expression" => {
            let narrow = view
                .field(node, "type")
                .is_some_and(|kind| NARROW.contains(&view.text(kind)));
            (!narrow).then(|| view.field(node, "value").and_then(inner)).flatten()
        }
        "binary_expression" => {
            let operator = view.marks(node);
            if !matches!(operator.trim(), "+" | "-" | "*" | "<<") {
                return None;
            }
            let (left, right) = (view.field(node, "left")?, view.field(node, "right")?);
            let mut found = inner(left).or_else(|| inner(right))?;
            if operator.trim() == "-" {
                found.subtracted.get_or_insert(node);
            }
            Some(found)
        }
        "call_expression" => {
            if let Some(source) = source(view, node) {
                return Some(Tainted {
                    source,
                    ..Tainted::default()
                });
            }
            match callee(view, node)? {
                name if CARRIES.contains(&name) => inner(receiver(view, node)?),
                "try_from" | "from" => {
                    let function = view.text(view.field(node, "function")?);
                    let narrow = NARROW.iter().any(|kind| function.starts_with(&format!("{kind}::")));
                    match arguments(view, node).as_slice() {
                        [only] if !narrow => inner(*only),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        "macro_invocation" => {
            let name = view.field(node, "macro").map_or("", |name| view.text(name));
            let list = view
                .children(node)
                .last()
                .copied()
                .filter(|list| view.kind(*list) == "token_tree")?;
            match view.children(list) {
                [only] if !BUILDING.contains(&name) && !name.starts_with("assert") => inner(*only),
                _ => None,
            }
        }
        "match_expression" => {
            let found = inner(view.field(node, "value")?)?;
            passes_through(view, node).then_some(found)
        }
        "identifier" => {
            let binding = bindings.resolve(node)?;
            let holder = binding.holder;
            if view.kind(holder) != "let_declaration" || view.field(holder, "pattern") != Some(binding.node) {
                return None;
            }
            if view
                .field(holder, "type")
                .is_some_and(|kind| NARROW.contains(&view.text(kind)))
            {
                return None;
            }
            let mut found = inner(view.field(holder, "value")?)?;
            found.held.push(binding.node);
            Some(found)
        }
        _ => None,
    }
}

fn passes_through(view: &View, node: u32) -> bool {
    view.below(node)
        .filter(|arm| view.kind(*arm) == "match_arm")
        .any(|arm| {
            let (Some(pattern), Some(value)) = (view.field(arm, "pattern"), view.field(arm, "value")) else {
                return false;
            };
            let bound = crate::rust::rules::support::bound(view, pattern);
            view.kind(value) == "identifier" && bound.iter().any(|name| name == view.text(value))
        })
}
