//! The part of `keyed-lookup.mts` that decides whether a receiver stays the same: a variable or a private field that
//! is only read.
use super::super::runs::{eslint_references, method_call_on};
use super::read_only::{field_name_of, is_assignment_target, is_private_field, is_read_only_use};
use crate::typescript::rules::repeated_runs::{some_node, unwrapped};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const MUTATORS: &[&str] = &["copyWithin", "fill", "pop", "push", "reverse", "shift", "sort", "splice", "unshift"];

fn is_mutation(node: Node) -> bool {
    let Some(method) = method_call_on(node) else { return false };
    if method.call.is_some() {
        return method.name.as_deref().is_some_and(|name| MUTATORS.contains(&name));
    }
    method.member.is_some_and(is_assignment_target)
}

fn variable_receiver<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let symbol = variable_of(scopes, identifier)?;
    let definition = first_def(scopes, identifier)?;
    if definition.kind != DefKind::Variable && definition.kind != DefKind::Parameter {
        return None;
    }
    let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
    let changed = eslint_references(scopes, symbol)
        .iter()
        .filter(|reference| !names.contains(&reference.identifier))
        .any(|reference| reference.write || is_mutation(reference.identifier) || !is_read_only_use(reference.identifier));
    if changed {
        return None;
    }
    if definition.kind == DefKind::Variable { definition.node.parent() } else { Some(definition.node) }
}

fn this_field(member: Node) -> Option<String> {
    let object = unwrapped(member.node("object")?);
    if object.is("ThisExpression") { field_name_of(member) } else { None }
}

fn is_constructor_code(node: Node, class_body: Node) -> bool {
    let method = class_body.nodes("body").into_iter().find(|element| element.contains(node));
    method.is_some_and(|method| method.is("MethodDefinition") && method.text("kind").as_deref() == Some("constructor"))
}

fn changes_field(node: Node, field: &str, class_body: Node) -> bool {
    if !node.is("MemberExpression") || this_field(node).as_deref() != Some(field) {
        return false;
    }
    if is_assignment_target(node) {
        return !is_constructor_code(node, class_body);
    }
    is_mutation(node) || !is_read_only_use(node)
}

fn field_receiver(member: Node) -> Option<Node> {
    let field = this_field(member)?;
    let class_body = member.ancestors().find(|ancestor| ancestor.is("ClassBody"))?;
    if !is_private_field(class_body, &field) {
        return None;
    }
    if some_node(class_body, &mut |node| changes_field(node, &field, class_body)) { None } else { Some(class_body) }
}

/// `receiverBoundary`: the code that holds the receiver's declaration, when nothing changes the receiver.
pub fn receiver_boundary<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> Option<Node<'v>> {
    if receiver.is("Identifier") {
        return variable_receiver(scopes, receiver);
    }
    if receiver.is("MemberExpression") { field_receiver(receiver) } else { None }
}
