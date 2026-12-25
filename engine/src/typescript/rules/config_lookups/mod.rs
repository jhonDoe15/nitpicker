//! Rules about how code reads its configuration: environment variables and tool config files.
pub(crate) mod env_reads;
pub mod single_folder;
pub mod undefined_only_env;
mod walk_up;

use crate::typescript::rules::support::view::{Node, Value};

pub fn name(node: Option<Node>) -> String {
    node.and_then(|node| node.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

/// `stringValue`: a string literal or a template without placeholders.
pub fn string_value(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Literal") {
        return node.text("value").map(|text| text.into_owned());
    }
    let quasis = node.nodes("quasis");
    if !node.is("TemplateLiteral") || !node.nodes("expressions").is_empty() {
        return None;
    }
    match quasis.first()?.get("value") {
        Value::Node(index) => node.view.at(index).text("cooked").map(|text| text.into_owned()),
        _ => None,
    }
}

/// A `null` literal: oxc writes a regular expression's and a big integer's value as `null` too.
pub fn is_null_literal(node: Node) -> bool {
    node.is("Literal") && node.get("value") == Value::Null && !node.has("regex") && !node.has("bigint")
}

pub fn first_argument(call: Node) -> Option<Node> {
    call.list("arguments").first().copied().flatten()
}
