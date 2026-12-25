//! Whether a value is the failure's own status or text, read as it is and not worked out from it.
use crate::typescript::rules::client_retries::File;
use crate::typescript::rules::client_retries::built_clients::{called_name, is_client_module};
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::syntax::{member_name, unwrapped};
use regex::Regex;
use std::sync::LazyLock;

pub static STATUS_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)status|code").expect("pattern"));
static DESCRIBING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)^(?:.*mess(?:age)?|.*msg|.*text|name|.*code|str|string)$").expect("pattern"));
const READING_CALLS: [&str; 8] = [
    "Number",
    "String",
    "parseInt",
    "stringify",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "trim",
];

pub fn last_name(node: Node) -> Option<String> {
    let named = unwrapped(node);
    if named.is("MemberExpression") {
        return member_name(named);
    }
    named
        .name()
        .filter(|_| named.is("Identifier"))
        .map(|name| name.into_owned())
}

fn read_nodes<'v>(file: &File<'_, '_, 'v>, node: Node<'v>) -> Vec<Node<'v>> {
    let resolved = resolve_constant(file.scopes, unwrapped(node));
    node.descendants().into_iter().chain(resolved.descendants()).collect()
}

fn is_read_as_is(nodes: &[Node]) -> bool {
    nodes.iter().all(|node| match node.kind() {
        "CallExpression" => READING_CALLS.contains(&called_name(*node).as_str()),
        "BinaryExpression" => node.text("operator").as_deref() == Some("instanceof"),
        "Identifier" => node.name().as_deref() != Some("constructor"),
        _ => true,
    })
}

fn is_named(node: Node, pattern: &Regex) -> bool {
    node.is("Identifier") && node.name().is_some_and(|name| pattern.is_match(&name))
}

pub fn is_status<'v>(file: &File<'_, '_, 'v>, node: Node<'v>) -> bool {
    let nodes = read_nodes(file, node);
    is_read_as_is(&nodes) && nodes.iter().any(|each| is_named(*each, &STATUS_NAME))
}

pub fn describes_failure<'v>(file: &File<'_, '_, 'v>, node: Node<'v>) -> bool {
    let nodes = read_nodes(file, node);
    is_read_as_is(&nodes)
        && nodes
            .iter()
            .any(|each| is_named(*each, &DESCRIBING) || each.is("TemplateLiteral"))
}

/// Whether a class comes from the package of a client, directly or as a member of what it exports.
pub fn is_client_error(file: &File, node: Node) -> bool {
    let mut root = unwrapped(node);
    while let Some(object) = root.node("object").filter(|_| root.is("MemberExpression")) {
        root = unwrapped(object);
    }
    file.binding(root)
        .is_some_and(|binding| is_client_module(&binding.module))
}
