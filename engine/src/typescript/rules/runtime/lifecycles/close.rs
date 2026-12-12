//! Ported from `scope/close-scopes.mts` and `closersOf` of `scope/close-owners.mts`: function names, the names of
//! close functions and the expressions that wrap a value.
use super::scopes::{all_nodes, is_function};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};

const CLOSE_NAMES: &[&str] = &[
    "close", "dispose", "destroy", "shutdown", "stop", "teardown", "disconnect", "end", "onModuleDestroy",
    "onApplicationShutdown", "beforeApplicationShutdown",
];

pub fn unwrap_expression(mut node: Node) -> Node {
    while matches!(node.kind(), "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" | "ChainExpression") {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn string_value(node: Node) -> Option<String> {
    match node.get("value") {
        value @ Value::Text(..) if node.is("Literal") => node.view.text(value).map(|text| text.into_owned()),
        _ => None,
    }
}

fn key_name(key: Node, computed: bool) -> Option<String> {
    if key.is("Identifier") && !computed {
        return name_of(Some(key));
    }
    if let Some(text) = string_value(key) {
        return Some(text);
    }
    if key.is("MemberExpression") && name_of(key.node("object")).as_deref() == Some("Symbol") {
        let property = name_of(key.node("property"));
        return matches!(property.as_deref(), Some("dispose" | "asyncDispose")).then(|| "dispose".to_string());
    }
    None
}

pub fn function_name(function: Node) -> Option<String> {
    if let Some(id) = function.node("id") {
        return name_of(Some(id));
    }
    let parent = function.parent()?;
    match parent.kind() {
        "MethodDefinition" | "Property" | "PropertyDefinition" => {
            if parent.node("value") != Some(function) {
                return None;
            }
            key_name(parent.node("key")?, parent.flag("computed"))
        }
        "VariableDeclarator" if parent.node("init") == Some(function) => name_of(parent.node("id")),
        "AssignmentExpression" if parent.node("right") == Some(function) => {
            let left = parent.node("left")?;
            name_of(Some(left)).or_else(|| if left.is("MemberExpression") { name_of(left.node("property")) } else { None })
        }
        _ => None,
    }
}

pub fn is_close_name(name: Option<&str>) -> bool {
    name.is_some_and(|name| CLOSE_NAMES.contains(&name))
}

fn container_of(function: Node) -> Option<Node> {
    let parent = function.parent()?;
    if matches!(parent.kind(), "MethodDefinition" | "PropertyDefinition") {
        return parent.parent();
    }
    function.ancestors().find(|ancestor| is_function(*ancestor) || matches!(ancestor.kind(), "ClassBody" | "Program"))
}

pub fn closers_of(container: Node) -> Vec<Node> {
    all_nodes(container)
        .into_iter()
        .filter(|node| is_function(*node) && is_close_name(function_name(*node).as_deref()) && container_of(*node) == Some(container))
        .collect()
}
