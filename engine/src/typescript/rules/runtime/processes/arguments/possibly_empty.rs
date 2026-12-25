//! `possibly-empty.mts`: whether a list is cut down by a filter or comes from a listing, and is used unchecked.
use super::list_sources::is_listing;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::loop_repeats::names::calls_method_in;
use crate::typescript::rules::runtime::processes::resolve::references_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_quality::test_calls::enclosing_function;

const NARROWING: [&str; 2] = ["filter", "flatMap"];

fn receiver_of(node: Node) -> Option<Node> {
    let value = if node.is("AwaitExpression") {
        node.node("argument")?
    } else {
        node
    };
    let callee = value
        .node("callee")
        .filter(|callee| value.is("CallExpression") && callee.is("MemberExpression"))?;
    callee.node("object")
}

fn filters_or_lists<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    let mut step = node;
    while let Some(current) = step {
        if calls_method_in(current, &NARROWING) || is_listing(env, Some(current)) {
            return true;
        }
        step = receiver_of(current);
    }
    false
}

/// `possiblyEmptyList`.
pub fn possibly_empty_list<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    if !node.is("Identifier") {
        return filters_or_lists(env, Some(node));
    }
    let Some(name) = node.name() else { return false };
    let Some(definition) = env.defs(node, &name).and_then(|defs| defs.into_iter().next()) else {
        return false;
    };
    let constant = definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const");
    if definition.kind != DefKind::Variable
        || !constant
        || !definition.node.node("id").is_some_and(|id| id.is("Identifier"))
    {
        return false;
    }
    let scope = enclosing_function(node);
    let declared_here = enclosing_function(definition.node) == scope;
    declared_here
        && filters_or_lists(env, definition.node.node("init"))
        && references_of(env, node, &name)
            .iter()
            .filter(|reference| reference.read || reference.as_type)
            .count()
            == 1
}
