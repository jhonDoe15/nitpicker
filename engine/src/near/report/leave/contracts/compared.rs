//! Whether a contract method only treats the fields of its own class, and the same ones on both sides.
use crate::near::tree::{Node, Tree};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern")
}

static LIBRARY: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:Objects|Arrays|Boolean|Byte|Character|Short|Integer|Long|Float|Double)$"));
static TYPE_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:[a-z][A-Za-z0-9_]*\.)*([A-Z][A-Za-z0-9_]*)$"));
static EQUALS_CALLS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:\?\.)?(?:equals|deepEquals|contentEquals|compare|compareTo|canEqual)$"));
static HASH_CALLS: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)hash|to(?:raw)?(?:int|long)bits$"));
static DECORATION: LazyLock<Regex> = LazyLock::new(|| pattern(r"^.*#|^\?\.|\(\)$"));

const COMPARED: [&str; 4] = ["==", "!=", "===", "!=="];
const PLAIN_KINDS: [&str; 13] = [
    "name",
    "this",
    "literal",
    "member",
    "type",
    "conditional",
    "none",
    "function",
    "parameters",
    "parameter",
    "block",
    "if",
    "declare",
];

fn qualified_name(node: &Tree) -> Option<String> {
    let mut parts = vec![node];
    while let Some(holder) = parts
        .last()
        .filter(|part| part.is("member"))
        .and_then(|part| part.children.first())
    {
        parts.push(holder);
    }
    let root = parts.last().copied()?;
    let free = (root.is("name") && !root.is_bound()) || root.is("type");
    let mut names: Vec<&str> = parts.iter().filter_map(|part| part.value.as_deref()).collect();
    (free && names.len() == parts.len()).then(|| {
        names.reverse();
        names.join(".")
    })
}

pub(super) fn same_library_type(left: &Tree, right: &Tree) -> bool {
    qualified_name(left).is_some_and(|name| Some(name) == qualified_name(right))
}

fn operands(node: &Node) -> Vec<&Tree> {
    if node.is("binary") {
        let compared = node.value.as_deref().is_some_and(|value| COMPARED.contains(&value));
        return if compared {
            node.children.iter().collect()
        } else {
            Vec::new()
        };
    }
    match node.children.split_first() {
        Some((callee, given)) if node.is("call") && !given.is_empty() => callee.children.iter().chain(given).collect(),
        _ => Vec::new(),
    }
}

fn is_same_member(comparison: &Node) -> bool {
    let mut own = HashSet::new();
    let mut other = Vec::new();
    for operand in operands(comparison) {
        let parts: Vec<&Tree> = super::super::super::nodes(operand)
            .into_iter()
            .filter(|node| node.is("member") || node.is("name"))
            .collect();
        let of_other = parts
            .iter()
            .any(|node| node.is("name") && node.binding.as_deref() == Some("bound"));
        let names = parts
            .iter()
            .filter(|node| node.binding.as_deref() != Some("bound"))
            .map(|node| {
                DECORATION
                    .replace_all(node.value.as_deref().unwrap_or(""), "")
                    .into_owned()
            });
        if of_other {
            other.extend(names);
        } else {
            own.extend(names);
        }
    }
    own.is_empty() || other.iter().all(|name| own.contains(name))
}

fn is_plain_call(node: &Node, calls: &Regex) -> bool {
    let Some((callee, given)) = node.children.split_first() else {
        return false;
    };
    let type_name = callee
        .children
        .first()
        .and_then(|holder| holder.value.as_deref())
        .and_then(|value| TYPE_NAME.captures(value))
        .map(|groups| groups.get(1).expect("group").as_str().to_owned());
    let own_helper = type_name.is_some_and(|name| !LIBRARY.is_match(&name));
    given.is_empty() || (calls.is_match(callee.value.as_deref().unwrap_or("undefined")) && !own_helper)
}

fn is_plain_part(node: &Node, hashing: bool) -> bool {
    let value = node.value.as_deref().unwrap_or("");
    match &*node.kind {
        "binary" | "unary" => {
            let operators: &[&str] = if hashing {
                &["+", "-", "*", "^", "|", "&", "<<", ">>", ">>>", "?:"]
            } else {
                &["&&", "||", "!", "instanceof", "is", "!is", "?:"]
            };
            COMPARED.contains(&value) || operators.contains(&value)
        }
        "expression" => value == "cast" || (!hashing && matches!(value, "as" | "as?" | "class")),
        "call" => is_plain_call(node, if hashing { &HASH_CALLS } else { &EQUALS_CALLS }),
        "return" | "evaluate" => true,
        "assign" => hashing,
        kind => PLAIN_KINDS.contains(&kind),
    }
}

pub(super) fn only_treats_fields(method: &str, tree: &Tree) -> bool {
    let hashing = match method {
        "equals" => false,
        "hashCode" => true,
        _ => return false,
    };
    let nodes = super::super::super::nodes(tree);
    nodes.iter().all(|node| is_plain_part(node, hashing)) && nodes.iter().all(|node| is_same_member(node))
}

pub(super) fn only_combines_fields(method: &str, tree: &Tree, (start, end): (i64, i64)) -> bool {
    method != "toString"
        && !super::super::super::nodes(tree).into_iter().any(|node| {
            matches!(&*node.kind, "for" | "while" | "do" | "foreach")
                && node.start.is_some_and(|first| first <= end)
                && node.end.is_some_and(|last| last >= start)
        })
}
