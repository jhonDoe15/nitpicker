//! The annotation of a parameter or a function: the written one, or in a JavaScript file the one of its
//! documentation comment.
use super::syntax::T;
use crate::typescript::types::tables::kind as K;

/// Whether TypeScript 7 made the type from a list of tags such as `@param {string} options.name`. The Node
/// check knows no type for such a parameter.
pub fn is_made_from_tags(t: T, kind: u32) -> bool {
    t.node_text(kind).starts_with('@')
}

pub fn is_script(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

/// The return type inside the function type documented for a function, or for the variable or default export it
/// is the value of, as in `/** @type {(cart: Cart) => string} */ const label = (cart) => cart.name`.
fn return_type_of_value(t: T, function: u32) -> Option<u32> {
    let holder = matches!(t.kind(function), K::ARROW_FUNCTION | K::FUNCTION_EXPRESSION)
        .then_some(function)
        .and_then(|function| t.parent(function))
        .filter(|holder| matches!(t.kind(*holder), K::VARIABLE_DECLARATION | K::EXPORT_ASSIGNMENT));
    let kind = holder
        .and_then(|holder| t.documented_child(holder, "type"))
        .or_else(|| t.documented_signature(function))?;
    match t.kind(kind) {
        K::FUNCTION_TYPE => t.child(kind, "type"),
        K::TYPE_LITERAL => t
            .listed(kind, "members")
            .into_iter()
            .find(|member| t.kind(*member) == K::CALL_SIGNATURE)
            .and_then(|signature| t.child(signature, "type")),
        _ => None,
    }
}

/// The annotation the Node check finds for a parameter or a function: the written one, or in a JavaScript
/// file the one in its `@param`, `@type` or `@returns` tag.
pub fn written_type(t: T, node: u32, script: bool) -> Option<u32> {
    let documented = || {
        t.documented_child(node, "type")
            .or_else(|| return_type_of_value(t, node))
    };
    t.child(node, "type").or_else(|| script.then(documented).flatten())
}

/// That annotation, when the Node check takes it for a type.
pub fn effective_type(t: T, node: u32, script: bool) -> Option<u32> {
    written_type(t, node, script).filter(|kind| !is_made_from_tags(t, *kind))
}
