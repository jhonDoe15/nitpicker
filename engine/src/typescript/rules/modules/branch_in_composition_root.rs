//! `no-branch-in-composition-root`: a composition root only wires features together, so it has no branch, loop or
//! defaulted value. A main guard, a guard that only throws and a `||` default that is a plain value stay allowed.
use super::process_globals::mentions_entry_point;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::composition_root::is_composition_root;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-branch-in-composition-root";
const MESSAGE: &str = "The composition root only wires features: it passes things in and does not branch, loop or default a missing value (`??`, `||`). Move this lookup or decision into the feature's adapters/ or domain/. A guard that only throws may stay: `const container = document.getElementById('root'); if (container === null) { throw new Error('#root is missing'); }` and then `createRoot(container)`. An exception fits only when this branch belongs here.";
const LOOPS: [&str; 5] = [
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
];
const DEFAULT_VALUES: [&str; 6] = [
    "Literal",
    "TemplateLiteral",
    "ObjectExpression",
    "ArrayExpression",
    "CallExpression",
    "NewExpression",
];

fn is_main_guard(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("IfStatement") && node.node("test").is_some_and(mentions_entry_point))
}

fn is_in_main_guard_test(node: Node) -> bool {
    std::iter::once(node).chain(node.ancestors()).any(|current| {
        let parent = current.parent();
        is_main_guard(parent) && parent.and_then(|parent| parent.node("test")) == Some(current)
    })
}

fn is_throw_only_guard(node: Node) -> bool {
    if !node.is("IfStatement") || node.node("alternate").is_some() {
        return false;
    }
    let Some(consequent) = node.node("consequent") else {
        return false;
    };
    let body = if consequent.is("BlockStatement") {
        consequent.nodes("body")
    } else {
        vec![consequent]
    };
    body.len() == 1 && body[0].is("ThrowStatement")
}

fn is_default_value(node: Node) -> bool {
    node.text("operator").as_deref() == Some("||")
        && node
            .node("right")
            .is_some_and(|right| DEFAULT_VALUES.contains(&right.kind()))
}

fn is_branch(node: Node) -> bool {
    match node.kind() {
        "IfStatement" | "ConditionalExpression" | "SwitchStatement" | "ChainExpression" => true,
        "LogicalExpression" => node.text("operator").as_deref() == Some("??") || is_default_value(node),
        kind => LOOPS.contains(&kind),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if !is_composition_root(context, RULE) {
        return;
    }
    let found: Vec<(u32, u32)> = view
        .nodes()
        .filter(|node| {
            is_branch(*node)
                && !(is_main_guard(Some(*node)) || is_in_main_guard_test(*node) || is_throw_only_guard(*node))
        })
        .map(|node| (node.start(), node.end()))
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
