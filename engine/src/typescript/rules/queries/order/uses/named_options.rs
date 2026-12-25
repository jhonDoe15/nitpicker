//! `named-options.mts`: the options object a `const` holds, when nothing can give it an order later.
use super::later_references;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::security_values::{defs, member_name, resolve_constant, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const ORDER_KEYS: [&str; 2] = ["orderBy", "order"];

fn is_find_call(call: Node) -> bool {
    let callee = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"));
    callee
        .and_then(member_name)
        .is_some_and(|name| name.starts_with("find"))
}

fn keeps_order(identifier: Node) -> bool {
    let site = outer_of(identifier);
    let Some(parent) = site.parent() else { return true };
    match parent.kind() {
        "MemberExpression" => {
            parent.node("object") == Some(site)
                && member_name(parent).is_some_and(|name| !ORDER_KEYS.contains(&name.as_str()))
        }
        "SpreadElement" | "ReturnStatement" => true,
        "CallExpression" => is_find_call(parent),
        _ => false,
    }
}

/// `namedOptions`: the argument itself, or what the `const` it names holds.
pub fn named_options<'s>(scopes: &Scopes<'_, 's>, argument: Node<'s>) -> Option<Node<'s>> {
    let target = unwrapped(argument);
    if !target.is("Identifier") {
        return Some(target);
    }
    let declared = defs(scopes, target);
    let kept = declared.iter().all(|definition| {
        later_references(scopes, definition.name)
            .iter()
            .all(|reference| keeps_order(reference.identifier))
    });
    if kept {
        resolve_constant(scopes, Some(target)).map(unwrapped)
    } else {
        None
    }
}
