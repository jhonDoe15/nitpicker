//! The scope lookups the process rules make: `referencesOf` of `constant-resolution.mts` and `wrappedExpression`
//! of `syntax-views.mts`, over the ESTree view.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::scope::Reference;
use crate::typescript::rules::support::view::Node;

/// `referencesOf`: the references of the variable a name has at a node, empty when no variable has it.
pub fn references_of<'v>(env: Env<'_, '_, 'v>, node: Node<'v>, name: &str) -> Vec<Reference<'v>> {
    env.scopes.variable_by_name(name, node.start()).map(|symbol| env.scopes.references_with_types(symbol)).unwrap_or_default()
}

/// `wrappedExpression`: what a wrapper of one of the kinds wraps.
pub fn wrapped_expression<'v>(node: Node<'v>, kinds: &[&str]) -> Option<Node<'v>> {
    if !kinds.contains(&node.kind()) {
        return None;
    }
    if node.is("AwaitExpression") { node.node("argument") } else { node.node("expression") }
}
