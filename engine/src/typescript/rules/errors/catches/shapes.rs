use super::super::caught_variables::declared;
use super::super::silent::names::{last_name, names_log};
use crate::typescript::rules::support::nodes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const LOG_METHODS: [&str; 7] = ["trace", "debug", "info", "warn", "error", "fatal", "log"];
const BOUNDARIES: [&str; 5] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "ClassDeclaration",
    "ClassExpression",
];
const TYPE_WRAPPERS: [&str; 4] = [
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];

pub fn in_catch_scope(node: Node, handler: Node) -> bool {
    for ancestor in node.ancestors() {
        if ancestor == handler {
            return true;
        }
        if BOUNDARIES.contains(&ancestor.kind()) {
            return false;
        }
    }
    false
}

pub fn unwrap(node: Node) -> Node {
    nodes::unwrap(node, &TYPE_WRAPPERS)
}
pub fn property_name(callee: Node) -> Option<String> {
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    (!callee.flag("computed"))
        .then(|| property.name().map(|name| name.to_string()))
        .flatten()
}

fn is_logger(receiver: Node) -> bool {
    last_name(receiver).is_some_and(|name| name == "debug" || names_log(&name))
}

pub fn log_level(call: Node) -> Option<String> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let name = property_name(callee)?;
    let receiver = callee.node("object")?;
    let console = last_name(receiver).as_deref() == Some("console");
    (console || (LOG_METHODS.contains(&name.as_str()) && is_logger(receiver))).then_some(name)
}

pub fn caught_references<'s>(scopes: &Scopes<'_, 's>, handler: Node<'s>) -> Vec<Node<'s>> {
    let Some(param) = handler.node("param") else {
        return Vec::new();
    };
    declared(scopes, param, handler)
        .into_iter()
        .flat_map(|symbol| scopes.references(symbol))
        .map(|reference| reference.identifier)
        .collect()
}
