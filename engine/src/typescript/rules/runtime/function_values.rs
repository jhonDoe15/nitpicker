//! `resolveFunction` of `constant-resolution.mts`: the function a name stands for.
use crate::typescript::rules::security_values::{defs, is_function_node};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

/// `isFunctionNode(node) ? node : resolveFunction(node)`: the function itself, or the function an identifier
/// names through its one function declaration or `const` initializer.
pub fn function_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    if is_function_node(node) {
        return Some(node);
    }
    if !node.is("Identifier") {
        return None;
    }
    let definitions = defs(scopes, node);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    match definition.kind {
        DefKind::FunctionName => Some(definition.node),
        DefKind::Variable if declaration_kind(definition.node) == Some("const") => {
            definition.node.node("init").filter(|init| is_function_node(*init))
        }
        _ => None,
    }
}

/// The `kind` of the declaration a declarator belongs to.
pub fn declaration_kind(declarator: Node) -> Option<&'static str> {
    let kind = declarator.parent()?.text("kind")?;
    ["const", "let", "var", "using", "await using"]
        .into_iter()
        .find(|candidate| *candidate == kind.as_ref())
}
