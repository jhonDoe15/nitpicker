//! What render must not do on every pass: `set-state-in-render` and `static-components`.
mod set_state;
mod static_components;

pub use set_state::{RULE as SET_STATE, check as set_state};
pub use static_components::{RULE as STATIC_COMPONENTS, check as static_components};

use super::{defs_of, is_function};
use crate::typescript::rules::react_x::unwrap;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

/// `resolveOrigin` of `@eslint-react/var`: the node the value of the name comes from, a destructured name's
/// initializer and a parameter's function included.
pub fn resolve_origin<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let symbol = super::variable(scopes, identifier)?;
    let definition = defs_of(scopes, symbol).into_iter().next()?;
    match definition.kind {
        DefKind::FunctionName | DefKind::ClassName | DefKind::ImportBinding => Some(definition.node),
        DefKind::Variable => definition
            .node
            .node("init")
            .filter(|init| !init.is("VariableDeclaration")),
        DefKind::Parameter => Some(definition.node).filter(|function| is_function(*function)),
        DefKind::Other if definition.node.is("TSEnumDeclaration") => Some(definition.node),
        DefKind::Other if definition.node.is("TSEnumMember") => definition.node.node("initializer"),
        _ => None,
    }
}

/// `isUseStateLikeCall` with no extra state hooks.
pub fn is_use_state_call(node: Node) -> bool {
    node.is("CallExpression") && crate::typescript::rules::react_x::callee_name(node).as_deref() == Some("useState")
}

/// `Extract.unwrap(node.callee)`.
pub fn callee(call: Node) -> Option<Node> {
    call.node("callee").map(unwrap)
}
