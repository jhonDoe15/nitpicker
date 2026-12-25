//! `no-inconsistent-comparator`: sort comparators that never return 0 or treat a missing `a` and a missing `b` alike.
//! Ported from `no-inconsistent-comparator.mts`.
mod both_orders;
mod checks;
mod outcomes;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use both_orders::answers_alike;
use checks::{is_side_independent, tests_missing_both_sides, tests_present_both_sides};
use outcomes::{
    Comparator, branches_of, comparator_of, is_non_zero_number, outcomes_of, returned_values, sorts_unique_items,
};

const RULE: &str = "no-inconsistent-comparator";
const NEVER_EQUAL: &str = "This comparator never returns 0, so equal items swap places and the result depends on the engine. Return `a - b`, `a.localeCompare(b)` or `0` when the keys are equal.";
const ASYMMETRIC: &str = "This branch returns the same value when `a` is missing and when `b` is missing, so the order depends on which one the engine passes first. Handle each side on its own: `a` missing sorts first, `b` missing sorts last.";
const SAME_BOTH_WAYS: &str = "This comparator can return the same sign for `(a, b)` and for `(b, a)`, so the order depends on which one the engine passes first. Return opposite signs for the two orders, and 0 when the items are equal.";

fn resolve_function<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    if !node.is("Identifier") {
        return None;
    }
    let found = defs(scopes, node);
    let [definition] = found.as_slice() else { return None };
    if definition.kind == DefKind::FunctionName {
        return Some(definition.node);
    }
    let constant = definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const");
    if constant {
        definition.node.node("init").filter(|init| is_function(*init))
    } else {
        None
    }
}

fn sorted_with<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Option<Node<'s>> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let name = callee.node("property").and_then(|property| property.name());
    if !matches!(name.as_deref(), Some("sort" | "toSorted")) {
        return None;
    }
    let arguments = call.list("arguments");
    let [Some(argument)] = arguments.as_slice() else {
        return None;
    };
    let resolved = if is_function(*argument) {
        *argument
    } else {
        resolve_function(scopes, *argument)?
    };
    is_function(resolved).then_some(resolved)
}

fn never_equal(comparator: &Comparator) -> bool {
    let outcomes: Vec<Node> = returned_values(comparator.function)
        .into_iter()
        .flat_map(outcomes_of)
        .collect();
    outcomes.len() >= 2 && outcomes.into_iter().all(is_non_zero_number)
}

fn asymmetric_branch<'v>(comparator: &Comparator<'v>) -> Option<Node<'v>> {
    branches_of(comparator.function)
        .into_iter()
        .find(|branch| {
            (tests_missing_both_sides(branch.test, comparator) && is_side_independent(branch.outcome, comparator))
                || (tests_present_both_sides(branch.test, comparator)
                    && is_side_independent(branch.otherwise, comparator))
        })
        .map(|branch| branch.node)
}

pub fn no_inconsistent_comparator(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(function) = sorted_with(scopes, call) else {
            continue;
        };
        let Some(comparator) = comparator_of(function) else {
            continue;
        };
        let Some(receiver) = call.node("callee").and_then(|callee| callee.node("object")) else {
            continue;
        };
        let source = &text[function.start() as usize..function.end() as usize];
        let unique = sorts_unique_items(receiver, source);
        if !unique && never_equal(&comparator) {
            found.push((function, NEVER_EQUAL));
        } else if let Some(branch) = asymmetric_branch(&comparator) {
            found.push((branch, ASYMMETRIC));
        } else if let Some(alike) = (!unique).then(|| answers_alike(text, &comparator)).flatten() {
            found.push((alike, SAME_BOTH_WAYS));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message.to_string());
    }
}
