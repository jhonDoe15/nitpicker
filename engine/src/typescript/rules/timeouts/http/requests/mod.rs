//! `forms/request-limits.mts`: whether a request that gets no timeout option is limited by the code that holds it: on
//! its chain, through the variable or the field of `this` it is kept in.
mod ends;
pub mod superagent;

use self::ends::{SentRequest, ends_without_answer};
use crate::typescript::rules::security_values::{member_name, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};

const CHAINED_LISTENERS: [&str; 5] = ["on", "once", "prependListener", "setHeader", "setNoDelay"];

fn chained_listener(request: Node<'_>) -> Option<Node<'_>> {
    let owner = request.parent().filter(|owner| owner.is("MemberExpression") && owner.node("object") == Some(request))?;
    let listener = member_name(owner).is_some_and(|name| CHAINED_LISTENERS.contains(&name.as_str()));
    owner.parent().filter(|outer| listener && outer.is("CallExpression") && outer.node("callee") == Some(owner))
}

fn chain_from(request: Node<'_>) -> Vec<Node<'_>> {
    std::iter::successors(Some(request), |request| chained_listener(*request)).collect()
}

fn holder_of(request: Node<'_>) -> Option<Node<'_>> {
    let parent = request.parent()?;
    match parent.kind() {
        "VariableDeclarator" => parent.node("id"),
        "AssignmentExpression" => parent.node("left"),
        _ => None,
    }
}

fn is_own_field(node: Node) -> bool {
    node.is("MemberExpression") && node.node("object").is_some_and(|object| object.is("ThisExpression"))
}

fn field_uses<'s>(view: &'s View, field: Node<'s>) -> Vec<Node<'s>> {
    let name = member_name(field);
    let owner = field.ancestors().find(|outer| outer.is("ClassBody")).unwrap_or_else(|| view.program());
    owner.descendants().into_iter().filter(|node| is_own_field(*node) && member_name(*node) == name).collect()
}

fn held_uses<'s>(view: &'s View, scopes: &Scopes<'_, 's>, holder: Node<'s>) -> Vec<Node<'s>> {
    if holder.is("Identifier") {
        let references = variable_of(scopes, holder).map(|variable| scopes.references(variable)).unwrap_or_default();
        return references.into_iter().map(|reference| reference.identifier).collect();
    }
    if is_own_field(holder) { field_uses(view, holder) } else { Vec::new() }
}

/// `hasOtherLimit`.
pub fn has_other_limit<'s>(view: &'s View, scopes: &Scopes<'_, 's>, call: Node<'s>) -> bool {
    let mut values = chain_from(call);
    let holder = values.iter().find_map(|value| holder_of(*value));
    values.extend(holder.map(|holder| held_uses(view, scopes, holder)).unwrap_or_default().into_iter().flat_map(chain_from));
    ends_without_answer(&SentRequest { scopes, call, values })
}
