//! `isAwaited` of `process-completion.mts`: whether a call, or the child it holds, is awaited.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

/// `memberName` of `test-code-analysis.mts`: a plain property name, or the text of a computed string literal.
pub fn member_name(member: Node) -> Option<String> {
    let property = member.node("property")?;
    let named = if member.flag("computed") {
        property.is("Literal") && matches!(property.get("value"), Value::Text(..))
    } else {
        property.is("Identifier")
    };
    if named {
        property
            .text(if member.flag("computed") { "value" } else { "name" })
            .map(Cow::into_owned)
    } else {
        None
    }
}

fn is_then_target(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.is("MemberExpression")
            && parent.node("object") == Some(node)
            && member_name(parent).as_deref() == Some("then")
    })
}

fn is_awaited_value(node: Node) -> bool {
    node.parent().is_some_and(|parent| parent.is("AwaitExpression")) || is_then_target(node)
}

/// `heldChild`: the uses of the variable a call is assigned to, without the declaration itself.
fn held_child<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Option<Vec<Node<'v>>> {
    let declarator = call
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator") && declarator.node("init") == Some(call))?;
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    let uses = references_of(env, id, &id.name()?)
        .into_iter()
        .filter(|reference| !is_declaration(reference.identifier, reference.write && !reference.read));
    Some(uses.map(|reference| reference.identifier).collect())
}

fn is_declaration(identifier: Node, writes_only: bool) -> bool {
    writes_only
        && identifier
            .parent()
            .is_some_and(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(identifier))
}

/// `isAwaited`.
pub fn is_awaited<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    if is_awaited_value(call) {
        return true;
    }
    let held = if call.parent().is_some_and(|parent| parent.is("VariableDeclarator")) {
        held_child(env, call)
    } else {
        Some(Vec::new())
    };
    held.unwrap_or_default().into_iter().any(is_awaited_value)
}
