//! `filled-keys.mts`: whether a lookup searches a collection this file fills, and never with a joined key.
use super::key_shapes::composite_parts;
use crate::typescript::rules::security_values::{defs, member_name, resolve_constant, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const FILLING_METHODS: [&str; 2] = ["set", "add"];

fn holds_joined_text<'s>(scopes: &Scopes<'_, 's>, value: Node<'s>) -> bool {
    let Some(resolved) = resolve_constant(scopes, Some(value)) else { return false };
    let mut pending = vec![resolved];
    while let Some(node) = pending.pop() {
        if composite_parts(scopes, node).is_some() {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

fn constructor_contents<'s>(scopes: &Scopes<'_, 's>, collection: Node<'s>) -> Option<Vec<Node<'s>>> {
    let definition = defs(scopes, collection).into_iter().next().filter(|definition| definition.kind == DefKind::Variable)?;
    let constant = definition.node.parent().is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    let init = definition.node.node("init").filter(|init| constant && init.is("NewExpression"))?;
    Some(init.nodes("arguments").into_iter().take(1).collect())
}

fn filled_key(identifier: Node) -> Option<Node> {
    let member = identifier.parent().filter(|member| member.is("MemberExpression") && member.node("object") == Some(identifier))?;
    member_name(member).filter(|name| FILLING_METHODS.contains(&name.as_ref()))?;
    let call = member.parent().filter(|call| call.is("CallExpression"))?;
    call.nodes("arguments").first().copied()
}

pub fn filled_without_joined_keys<'s>(scopes: &Scopes<'_, 's>, collection: Node<'s>) -> bool {
    if !collection.is("Identifier") {
        return false;
    }
    let (Some(symbol), Some(mut values)) = (variable_of(scopes, collection), constructor_contents(scopes, collection)) else { return false };
    values.extend(scopes.references(symbol).into_iter().filter_map(|reference| filled_key(reference.identifier)));
    !values.is_empty() && !values.into_iter().any(|value| holds_joined_text(scopes, value))
}
