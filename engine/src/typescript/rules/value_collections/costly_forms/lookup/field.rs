//! `field.mts`: whether a private field holds the same list while it is searched.
use super::super::scans::repetition::repeats_around;
use super::read_only::{field_name_of, is_assignment_target, is_private_field, is_read_only_use};
use super::receivers::{KEEPING_METHODS, MUTATORS, is_mutation};
use crate::typescript::rules::repeated_runs::{is_function, member_name, outer_of, some_node, unwrapped};
use crate::typescript::rules::repeated_work::first_def;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub fn this_field(member: Node) -> Option<String> {
    let object = unwrapped(member.node("object")?);
    if object.is("ThisExpression") {
        field_name_of(member)
    } else {
        None
    }
}

fn is_constructor_code(node: Node, class_body: Node) -> bool {
    let method = class_body
        .nodes("body")
        .into_iter()
        .find(|element| element.contains(node));
    method.is_some_and(|method| method.is("MethodDefinition") && method.text("kind").as_deref() == Some("constructor"))
}

fn is_in_method(node: Node, class_body: Node) -> bool {
    class_body
        .nodes("body")
        .into_iter()
        .any(|element| element.contains(node) && element.is("MethodDefinition"))
}

fn touches_field(node: Node, field: &str) -> bool {
    node.is("MemberExpression") && this_field(node).as_deref() == Some(field)
}

fn is_handed_in<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let value = unwrapped(node);
    if value.is("MemberExpression") {
        return value.node("object").is_some_and(|object| is_handed_in(scopes, object));
    }
    let definition = value.is("Identifier").then(|| first_def(scopes, value)).flatten();
    definition.is_some_and(|definition| {
        definition.kind == DefKind::Parameter
            && definition
                .node
                .parent()
                .is_some_and(|parent| parent.is("MethodDefinition"))
    })
}

fn calls_handed_in<'v>(scopes: &Scopes<'_, 'v>, callee: Node<'v>) -> bool {
    if !callee.is("MemberExpression") {
        return is_handed_in(scopes, callee);
    }
    let name = member_name(callee).unwrap_or_default();
    !KEEPING_METHODS.contains(&name.as_str())
        && !MUTATORS.contains(&name.as_str())
        && callee.node("object").is_some_and(|object| is_handed_in(scopes, object))
}

fn may_refill<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    if node.is("AwaitExpression") || node.is("YieldExpression") {
        return true;
    }
    if !node.is("CallExpression") {
        return false;
    }
    let Some(callee) = node.node("callee").map(unwrapped) else {
        return false;
    };
    let own = callee.is("MemberExpression")
        && callee
            .node("object")
            .is_some_and(|object| unwrapped(object).is("ThisExpression"));
    own || node
        .nodes("arguments")
        .into_iter()
        .any(|argument| argument.is("ThisExpression"))
        || calls_handed_in(scopes, callee)
}

fn repeated_code(search: Node) -> Vec<Node> {
    let calls = search
        .ancestors()
        .filter(|node| is_function(*node))
        .filter_map(|node| outer_of(node).parent().filter(|call| call.is("CallExpression")));
    repeats_around(search).into_iter().chain(calls).collect()
}

/// The class, when the field is private and nothing fills it while the search repeats.
pub fn field_source<'v>(scopes: &Scopes<'_, 'v>, member: Node<'v>) -> Option<Node<'v>> {
    let field = this_field(member)?;
    let class_body = member.ancestors().find(|ancestor| ancestor.is("ClassBody"))?;
    if !is_private_field(class_body, &field) {
        return None;
    }
    let mut refilled = false;
    let changed = some_node(class_body, &mut |node| {
        if !touches_field(node, &field) {
            return false;
        }
        if is_assignment_target(node) {
            if is_constructor_code(node, class_body) {
                return false;
            }
            refilled = true;
            return !is_in_method(node, class_body);
        }
        is_mutation(node) || !is_read_only_use(node)
    });
    let unsafe_refill = refilled
        && repeated_code(member).into_iter().any(|code| {
            some_node(code, &mut |node| {
                may_refill(scopes, node) || (touches_field(node, &field) && is_assignment_target(node))
            })
        });
    (!changed && !unsafe_refill).then_some(class_body)
}
