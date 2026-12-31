//! Reads a node from its JSON.
use super::{Node, Text, Tree};
use crate::near::tree::words::word;
use serde::Deserialize;
use std::borrow::Cow;
use std::sync::Arc;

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

/// The tree of its JSON.
pub fn read(json: &str) -> Result<Tree, serde_json::Error> {
    let mut input = serde_json::Deserializer::from_str(json);
    input.disable_recursion_limit();
    let raw = RawNode::deserialize(&mut input)?;
    input.end()?;
    Ok(from_raw(raw))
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
