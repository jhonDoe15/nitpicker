use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const WIDE: &[&str] = &["u32", "u64", "i32", "i64"];

const ORDERS: &[&str] = &["BigEndian", "LittleEndian", "NetworkEndian", "BE", "LE"];

const FROM_BYTES: &[&str] = &["from_be_bytes", "from_le_bytes", "from_ne_bytes"];

const DEPTH: usize = 12;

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

pub fn tainted(view: &View, bindings: &Bindings, size: u32) -> Option<Tainted> {
    Walk { view, bindings }.tainted(size, DEPTH)
}

struct Walk<'v, 'f> {
    view: &'v View<'f>,
    bindings: &'v Bindings,
}

fn is_narrow(view: &View, holder: u32) -> bool {
    view.field(holder, "type")
        .is_some_and(|kind| NARROW.contains(&view.text(kind)))
}

/// The receiver or only argument that a call or macro gives back.
fn carried(view: &View, node: u32) -> Option<u32> {
    if view.kind(node) == "macro_invocation" {
        let name = view.field(node, "macro").map_or("", |name| view.text(name));
        let list = view.children(node).last().copied();
        let list = list.filter(|list| view.kind(*list) == "token_tree")?;
        return match view.children(list) {
            [only] if !BUILDING.contains(&name) && !name.starts_with("assert") => Some(*only),
            _ => None,
        };
    }
    match callee(view, node)? {
        name if CARRIES.contains(&name) => receiver(view, node),
        "try_from" | "from" => {
            let function = view.text(view.field(node, "function")?);
            let narrow = NARROW.iter().any(|kind| function.starts_with(&format!("{kind}::")));
            match arguments(view, node).as_slice() {
                [only] if !narrow => Some(*only),
                _ => None,
            }
        }
        _ => None,
    }
}

impl Walk<'_, '_> {
    fn tainted(&self, node: u32, depth: usize) -> Option<Tainted> {
        let view = self.view;
        let depth = depth.checked_sub(1)?;
        let inner = |at: u32| self.tainted(at, depth);
        match view.kind(node) {
            "try_expression" | "await_expression" | "parenthesized_expression" => {
                inner(view.children(node).first().copied()?)
            }
            "type_cast_expression" if is_narrow(view, node) => None,
            "type_cast_expression" => view.field(node, "value").and_then(inner),
            "binary_expression" => {
                let operator = view.marks(node).trim();
                if !matches!(operator, "+" | "-" | "*" | "<<") {
                    return None;
                }
                let (left, right) = (view.field(node, "left")?, view.field(node, "right")?);
                let mut found = inner(left).or_else(|| inner(right))?;
                if operator == "-" {
                    found.subtracted.get_or_insert(node);
                }
                Some(found)
            }
            "call_expression" => match source(view, node) {
                Some(source) => Some(Tainted {
                    source,
                    ..Tainted::default()
                }),
                None => carried(view, node).and_then(inner),
            },
            "macro_invocation" => carried(view, node).and_then(inner),
            "match_expression" => {
                let found = inner(view.field(node, "value")?)?;
                passes_through(view, node).then_some(found)
            }
            "identifier" => self.named(node, depth),
            _ => None,
        }
    }

    fn named(&self, node: u32, depth: usize) -> Option<Tainted> {
        let view = self.view;
        let binding = self.bindings.resolve(node)?;
        let holder = binding.holder;
        let is_let = view.kind(holder) == "let_declaration" && view.field(holder, "pattern") == Some(binding.node);
        if !is_let || is_narrow(view, holder) {
            return None;
        }
        let mut found = self.tainted(view.field(holder, "value")?, depth)?;
        found.held.push(binding.node);
        Some(found)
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
