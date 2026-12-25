//! `no-constant-lookup-in-loop` and `constant-arguments.mts`: arguments that are constants all the way down.
pub mod constant_lookup;
pub mod dom;
pub mod package_lookup_per_item;
pub mod package_lookups;
pub mod urls;

use crate::typescript::rules::repeated_work::is_global;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MAX_PARTS: usize = 50;
const LEAVES: &[&str] = &[
    "Literal",
    "TemplateLiteral",
    "ArrayExpression",
    "ObjectExpression",
    "UnaryExpression",
];

/// `globalName` of `construction-kinds.mts`: an unbound name.
pub fn global_name(scopes: &Scopes, node: Node, name: &str) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some(name) && is_global(scopes, node)
}

fn parts(node: Node) -> Vec<Option<Node>> {
    match node.kind() {
        "ArrayExpression" => node.list("elements"),
        "ObjectExpression" => node
            .nodes("properties")
            .into_iter()
            .map(|entry| {
                entry
                    .node("value")
                    .filter(|_| entry.is("Property") && !entry.flag("computed"))
            })
            .collect(),
        "UnaryExpression" => vec![node.node("argument")],
        "TemplateLiteral" => node.nodes("expressions").into_iter().map(Some).collect(),
        _ => Vec::new(),
    }
}

/// `constantArguments`: every argument resolves to a literal, a list, an object or `undefined`, and so do their parts.
pub fn constant_arguments(scopes: &Scopes, call: Node) -> bool {
    let mut pending: Vec<Option<Node>> = call.list("arguments");
    let mut index = 0;
    while index < pending.len() {
        let value = pending[index].and_then(|current| resolve_constant(scopes, Some(current)));
        let Some(value) = value else { return false };
        if !(LEAVES.contains(&value.kind()) || global_name(scopes, value, "undefined")) || pending.len() > MAX_PARTS {
            return false;
        }
        pending.extend(parts(value));
        index += 1;
    }
    true
}
