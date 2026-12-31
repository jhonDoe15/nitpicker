//! Reads a node from its JSON.
use super::{Node, Text, Tree};
use crate::near::units::TreeNode;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawNode<'a> {
    #[serde(borrow)]
    kind: Cow<'a, str>,
    #[serde(default, borrow)]
    children: Vec<RawNode<'a>>,
    #[serde(borrow)]
    value: Option<Cow<'a, str>>,
    #[serde(borrow)]
    text: Option<Cow<'a, str>>,
    #[serde(borrow)]
    item: Option<Cow<'a, str>>,
    #[serde(borrow)]
    literal: Option<Cow<'a, str>>,
    #[serde(borrow)]
    binding: Option<Cow<'a, str>>,
    start: Option<i64>,
    end: Option<i64>,
    #[serde(default)]
    unstable: bool,
    #[serde(default)]
    address_taken: bool,
}

const WORDS: [&str; 41] = [
    "name",
    "member",
    "call",
    "literal",
    "block",
    "evaluate",
    "declare",
    "type",
    "none",
    "return",
    "binary",
    "if",
    "assign",
    "new",
    "expression",
    "statement",
    "parameter",
    "parameters",
    "function",
    "lambda",
    "unary",
    "index",
    "conditional",
    "throw",
    "this",
    "foreach",
    "for",
    "while",
    "do",
    "break",
    "continue",
    "update",
    "bound",
    "free",
    "number",
    "string",
    "boolean",
    "null",
    "char",
    "enum",
    "undefined",
];
static OTHER_WORDS: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);

/// The text as one of the few words a node kind, literal or binding is.
fn word(text: &str) -> &'static str {
    if let Some(known) = WORDS.iter().find(|word| **word == text) {
        return known;
    }
    let mut others = OTHER_WORDS.lock().expect("the words");
    others.get(text).copied().unwrap_or_else(|| {
        let kept: &'static str = Box::leak(text.to_string().into_boxed_str());
        others.insert(kept);
        kept
    })
}

/// The tree of its JSON.
pub fn read(json: &str) -> Result<Tree, serde_json::Error> {
    let mut input = serde_json::Deserializer::from_str(json);
    input.disable_recursion_limit();
    let raw = RawNode::deserialize(&mut input)?;
    input.end()?;
    Ok(from_raw(raw))
}

/// The tree of a function that the engine has read itself.
pub fn tree_of(node: &TreeNode) -> Tree {
    let TreeNode {
        kind,
        value,
        literal,
        children,
        start,
        end,
        binding,
        text,
        item,
        unstable,
    } = node;
    let written = |value: &Option<String>| value.as_deref().map(Text::from);
    Arc::new(Node {
        kind,
        children: children.iter().map(tree_of).collect(),
        value: written(value),
        text: written(text),
        item: written(item),
        literal: *literal,
        binding: *binding,
        start: start.map(i64::from),
        end: end.map(i64::from),
        unstable: *unstable == Some(true),
        ..Node::default()
    })
}

pub fn from_raw(raw: RawNode) -> Tree {
    let text = |value: Option<Cow<str>>| value.map(Text::from);
    Arc::new(Node {
        kind: word(&raw.kind),
        children: raw.children.into_iter().map(from_raw).collect(),
        value: text(raw.value),
        text: text(raw.text),
        item: text(raw.item),
        literal: raw.literal.as_deref().map(word),
        binding: raw.binding.as_deref().map(word),
        start: raw.start,
        end: raw.end,
        unstable: raw.unstable,
        address_taken: raw.address_taken,
        ..Node::default()
    })
}
