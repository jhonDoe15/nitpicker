//! Builds the tree of a function from its JSON or from the unit the engine has parsed, and checks its shape.
use super::words::word;
use super::{Node, Text, Tree};
use crate::near::units::TreeNode;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Deserialize)]
pub struct RawNode {
    kind: String,
    #[serde(default)]
    children: Vec<RawNode>,
    #[serde(default, deserialize_with = "strict")]
    value: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    text: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    item: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    binding: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    literal: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    commutes: Option<bool>,
    #[serde(default)]
    unstable: bool,
    #[serde(default, deserialize_with = "strict")]
    start: Option<i64>,
    #[serde(default, deserialize_with = "strict")]
    end: Option<i64>,
}

fn strict<'de, D: serde::Deserializer<'de>, Value: Deserialize<'de>>(input: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(input).map(Some)
}

fn arity(kind: &str) -> Option<usize> {
    Some(match kind {
        "function" | "if" | "declare" | "conditional" => 3,
        "parameter" | "while" | "do" | "binary" | "assign" | "index" | "lambda" => 2,
        "return" | "throw" | "evaluate" | "unary" | "update" | "member" => 1,
        "for" | "foreach" => 4,
        "break" | "continue" | "name" | "literal" | "this" | "type" | "none" => 0,
        _ => return None,
    })
}

fn block_slots(kind: &str) -> &'static [usize] {
    match kind {
        "if" | "while" => &[1],
        "for" => &[0, 2, 3],
        "do" => &[0],
        "foreach" => &[3],
        "function" => &[2],
        _ => &[],
    }
}

pub fn from_unit(node: &TreeNode) -> Tree {
    from_unit_with(node, &HashMap::new())
}

/// `from_unit`, where a free name of the map stands for what the map says.
pub fn from_unit_with(node: &TreeNode, names: &HashMap<String, String>) -> Tree {
    let free = node.text.as_ref().filter(|_| node.binding == Some("free"));
    let written = |value: &Option<String>| value.as_deref().map(Text::from);
    let named = free.and_then(|text| names.get(text)).or(node.value.as_ref());
    let children = node.children.iter().map(|child| from_unit_with(child, names));
    checked(Node {
        kind: node.kind,
        children: children.collect(),
        value: named.map(|value| Text::from(value.as_str())),
        text: written(&node.text),
        item: written(&node.item),
        binding: node.binding,
        literal: node.literal,
        commutes: None,
        unstable: node.unstable == Some(true),
        start: node.start.map(i64::from),
        end: node.end.map(i64::from),
    })
}

pub fn text(value: Option<String>) -> Option<Text> {
    value.map(Text::from)
}

const PROTOTYPE_NAMES: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

pub fn normalized(raw: RawNode) -> Tree {
    checked(Node {
        kind: word(&raw.kind),
        children: raw.children.into_iter().map(normalized).collect(),
        value: text(raw.value),
        text: text(raw.text),
        item: text(raw.item),
        binding: raw.binding.as_deref().map(word),
        literal: raw.literal.as_deref().map(word),
        commutes: raw.commutes,
        unstable: raw.unstable,
        start: raw.start,
        end: raw.end,
    })
}

/// The node, once its shape is what the rules rely on.
fn checked(node: Node) -> Tree {
    let (kind, children) = (node.kind, &node.children);
    assert!(
        !PROTOTYPE_NAMES.contains(&kind),
        "near-duplicate tree: {} is not a node kind",
        kind
    );
    if let Some(count) = arity(kind) {
        let valued_break = kind == "break" && children.len() == 1;
        assert!(
            children.len() == count || valued_break,
            "near-duplicate tree: {} needs {count} children",
            kind
        );
    }
    for slot in block_slots(kind) {
        assert!(
            children[*slot].kind == "block",
            "near-duplicate tree: child {slot} of {} must be a block",
            kind
        );
    }
    if kind == "name" {
        assert!(
            matches!(node.binding, Some("bound" | "free")),
            "near-duplicate tree: a name needs binding"
        );
    }
    Arc::new(node)
}
