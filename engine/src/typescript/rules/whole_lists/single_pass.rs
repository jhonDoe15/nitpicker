//! `no-mapped-copy-for-single-pass`: a list that grows with the input mapped into a new array only to be handed to a
//! function that walks it once. Ported from `no-mapped-copy-for-single-pass.mts`.
use super::json_text::is_named_member;
use super::{is_loop, is_unbounded_list, references_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::is_function;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_quality::test_calls::resolve_function;

const RULE: &str = "no-mapped-copy-for-single-pass";
const MESSAGE: &str = "This maps or filters a list that grows with the input into a new array only to hand it to a function that walks it once. The new array and every object in it stay alive next to the original until the walk ends, and survive long enough to reach the old generation. Map each item as it is consumed instead: a generator (function* over the list that yields the mapped item) or the mapping inside the loop.";
const COPY_STEPS: &[&str] = &["map", "filter", "flatMap"];

fn copied_list<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    if node.is("ArrayExpression") {
        let elements = node.list("elements");
        let only = match elements.as_slice() {
            [Some(only)] => Some(*only),
            _ => None,
        };
        return only
            .filter(|only| only.is("SpreadElement"))
            .and_then(|only| only.node("argument"))
            .is_some_and(|argument| is_unbounded_list(scopes, argument));
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
    callee.is_some_and(|callee| COPY_STEPS.contains(&name_of(callee.node("property")).unwrap_or_default().as_str()))
        && is_unbounded_list(scopes, node)
}

fn walks_once(reference: Node) -> bool {
    let Some(parent) = reference.parent() else { return false };
    match parent.kind() {
        "ForOfStatement" => parent.node("right") == Some(reference),
        "YieldExpression" => parent.flag("delegate"),
        "CallExpression" => {
            is_named_member(parent.node("callee"), "Readable", "from")
                && parent.list("arguments").first().copied().flatten() == Some(reference)
        }
        _ => false,
    }
}

fn repeated_within(reference: Node, target: Node) -> bool {
    let ancestors: Vec<Node> = reference.ancestors().collect();
    let end = ancestors
        .iter()
        .position(|ancestor| *ancestor == target)
        .unwrap_or(ancestors.len().saturating_sub(1));
    ancestors
        .get(1..end.max(1))
        .unwrap_or_default()
        .iter()
        .any(|ancestor| is_loop(*ancestor) || is_function(*ancestor))
}

fn walked_once(references: &[Reference], target: Node) -> bool {
    match references {
        [only] => walks_once(only.identifier) && !repeated_within(only.identifier, target),
        _ => false,
    }
}

fn iterates_once<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>, index: usize) -> bool {
    let Some(target) = resolve_function(scopes, call.node("callee")) else {
        return false;
    };
    let Some(parameter) = target
        .nodes("params")
        .get(index)
        .copied()
        .filter(|parameter| parameter.is("Identifier"))
    else {
        return false;
    };
    walked_once(&references_of(scopes, parameter), target)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        for (index, argument) in node.nodes("arguments").into_iter().enumerate() {
            if copied_list(scopes, argument) && iterates_once(scopes, node, index) {
                found.push(argument);
            }
        }
    }
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
