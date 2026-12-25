//! `forms/request-limits.mts`: whether a request that gets no timeout option is limited by the code that holds it: on
//! its chain, through the variable or the field of `this` it is kept in.
mod ends;
pub mod superagent;

use self::ends::{SentRequest, ends_without_answer};
use crate::typescript::rules::security_values::{member_name, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::cell::RefCell;
use std::collections::HashMap;

const CHAINED_LISTENERS: [&str; 5] = ["on", "once", "prependListener", "setHeader", "setNoDelay"];

fn chained_listener(request: Node<'_>) -> Option<Node<'_>> {
    let owner = request
        .parent()
        .filter(|owner| owner.is("MemberExpression") && owner.node("object") == Some(request))?;
    let listener = member_name(owner).is_some_and(|name| CHAINED_LISTENERS.contains(&name.as_str()));
    owner
        .parent()
        .filter(|outer| listener && outer.is("CallExpression") && outer.node("callee") == Some(owner))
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

type FieldUses<'s> = HashMap<Option<String>, Vec<Node<'s>>>;

/// The uses of every field of `this`, by the class that holds them, read once for all its requests.
#[derive(Default)]
pub struct OwnFields<'s>(RefCell<HashMap<u32, FieldUses<'s>>>);

fn own_fields(owner: Node<'_>) -> FieldUses<'_> {
    let mut uses = FieldUses::new();
    for node in owner.descendants().into_iter().filter(|node| is_own_field(*node)) {
        uses.entry(member_name(node)).or_default().push(node);
    }
    uses
}

impl<'s> OwnFields<'s> {
    fn uses(&self, field: Node<'s>) -> Vec<Node<'s>> {
        let owner = field
            .ancestors()
            .find(|outer| outer.is("ClassBody"))
            .unwrap_or_else(|| field.view.program());
        let mut classes = self.0.borrow_mut();
        classes
            .entry(owner.index)
            .or_insert_with(|| own_fields(owner))
            .get(&member_name(field))
            .cloned()
            .unwrap_or_default()
    }
}

fn held_uses<'s>(fields: &OwnFields<'s>, scopes: &Scopes<'_, 's>, holder: Node<'s>) -> Vec<Node<'s>> {
    if holder.is("Identifier") {
        let references = variable_of(scopes, holder)
            .map(|variable| scopes.references(variable))
            .unwrap_or_default();
        return references.into_iter().map(|reference| reference.identifier).collect();
    }
    if is_own_field(holder) {
        fields.uses(holder)
    } else {
        Vec::new()
    }
}

/// `hasOtherLimit`.
pub fn has_other_limit<'s>(fields: &OwnFields<'s>, scopes: &Scopes<'_, 's>, call: Node<'s>) -> bool {
    let mut values = chain_from(call);
    let holder = values.iter().find_map(|value| holder_of(*value));
    values.extend(
        holder
            .map(|holder| held_uses(fields, scopes, holder))
            .unwrap_or_default()
            .into_iter()
            .flat_map(chain_from),
    );
    ends_without_answer(&SentRequest::of(scopes, call, values))
}
