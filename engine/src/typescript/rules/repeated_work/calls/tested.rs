//! `tested-then-used.mts`: a costly call tested in a condition and made again to use its result.
use super::{Tokens, is_costly_pure_looking, is_fs_call, is_settled};
use crate::engine::nodes::highest;
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const SPINE_UNARY: &[&str] = &["!", "typeof", "-", "+", "void"];
const EQUALITY: &[&str] = &["===", "!==", "==", "!="];
const WRAPPERS: &[&str] = &[
    "AwaitExpression",
    "ChainExpression",
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
];
const STEP_WRAPPERS: &[&str] = &[
    "ChainExpression",
    "TSNonNullExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
];

fn spine_step(node: Node) -> Option<Node> {
    match node.kind() {
        "MemberExpression" => node.node("object"),
        "CallExpression" => node.node("callee"),
        "BinaryExpression" | "LogicalExpression" => node.node("left"),
        "UnaryExpression" => node
            .node("argument")
            .filter(|_| SPINE_UNARY.contains(&node.text("operator").unwrap_or_default().as_ref())),
        "AwaitExpression" => node.node("argument"),
        kind if STEP_WRAPPERS.contains(&kind) => node.node("expression"),
        _ => None,
    }
}

fn spine(expression: Option<Node>) -> Vec<Node> {
    std::iter::successors(expression, |node| spine_step(*node)).collect()
}

fn spine_calls(expression: Option<Node>) -> Vec<Node> {
    spine(expression)
        .into_iter()
        .filter(|node| node.is("CallExpression"))
        .collect()
}

fn last_tested(test: Node) -> Node {
    let steps: Vec<Node> = std::iter::successors(Some(test), |node| {
        let value = plain(*node);
        if value.is("LogicalExpression") {
            value.node("right")
        } else {
            None
        }
    })
    .collect();
    plain(*steps.last().unwrap_or(&test))
}

fn settled_around(node: Node, inner: Node) -> bool {
    let mut item = node;
    loop {
        if item == inner {
            return true;
        }
        let Some(toward) = spine_step(item) else { return false };
        if !toward.contains(inner)
            || !item
                .children()
                .into_iter()
                .all(|child| child == toward || is_settled(child))
        {
            return false;
        }
        item = toward;
    }
}

fn first_use(statement: Node) -> Option<Node> {
    let value = if statement.is("BlockStatement") {
        statement.nodes("body").into_iter().next()
    } else {
        Some(statement)
    }?;
    match value.kind() {
        "ExpressionStatement" => value.node("expression"),
        "ReturnStatement" | "ThrowStatement" => value.node("argument"),
        "VariableDeclaration" => value
            .nodes("declarations")
            .into_iter()
            .next()
            .and_then(|declarator| declarator.node("init")),
        _ => None,
    }
}

fn uses_of(node: Node) -> Option<(Node, Vec<Option<Node>>)> {
    match node.kind() {
        "LogicalExpression" => Some((node.node("left")?, vec![node.node("right")])),
        "ConditionalExpression" => Some((
            node.node("test")?,
            vec![node.node("consequent"), node.node("alternate")],
        )),
        "IfStatement" => Some((
            node.node("test")?,
            vec![
                node.node("consequent").and_then(first_use),
                node.node("alternate").and_then(first_use),
            ],
        )),
        _ => None,
    }
}

fn is_nullish(node: Node) -> bool {
    let value = plain(node);
    value.is_null_value()
        || (value.is("Identifier") && value.name().as_deref() == Some("undefined"))
        || (value.is("UnaryExpression") && value.text("operator").as_deref() == Some("void"))
}

fn wrapped(call: Node) -> Node {
    highest(call, Node::parent, |parent, _| WRAPPERS.contains(&parent.kind()))
}
fn compares_itself(node: Node, call: Node) -> bool {
    let outer = wrapped(call);
    if node.is("BinaryExpression") {
        let operator = node.text("operator").unwrap_or_default();
        return node.node("left") == Some(outer)
            && !(EQUALITY.contains(&operator.as_ref()) && node.node("right").is_some_and(is_nullish));
    }
    node.is("UnaryExpression") && node.text("operator").as_deref() != Some("!") && node.node("argument") == Some(outer)
}

fn tests_presence(test: Node, call: Node) -> bool {
    let nodes = spine(Some(test));
    let end = nodes.iter().position(|node| *node == call).unwrap_or(nodes.len());
    !nodes[..end].iter().any(|node| compares_itself(*node, call))
}

fn used_as_value(usage: Node, call: Node) -> bool {
    let outer = wrapped(call);
    outer == usage
        || outer
            .parent()
            .is_some_and(|parent| parent.is("MemberExpression") && parent.node("object") == Some(outer))
}

/// `testedThenUsed`: the first call of a test and the same call made again to use the result.
pub fn tested_then_used<'s>(scopes: &Scopes<'_, 's>, tokens: &Tokens, node: Node<'s>) -> Option<(Node<'s>, Node<'s>)> {
    let (test, uses) = uses_of(node)?;
    let tested = last_tested(test);
    let candidates: Vec<Node> = spine_calls(Some(tested))
        .into_iter()
        .filter(|call| {
            is_costly_pure_looking(scopes, *call)
                && !call.parent().is_some_and(|parent| parent.is("AwaitExpression"))
                && !call
                    .node("callee")
                    .is_some_and(|callee| is_fs_call(scopes, plain(callee)))
                && settled_around(tested, *call)
                && tests_presence(tested, *call)
        })
        .collect();
    if candidates.is_empty() {
        return None;
    }
    for usage in uses.into_iter().flatten() {
        let second = spine_calls(Some(usage))
            .into_iter()
            .find(|call| used_as_value(usage, *call) && candidates.iter().any(|first| tokens.same(*first, *call)));
        if let Some(second) = second {
            if let Some(first) = candidates.iter().find(|call| tokens.same(**call, second)) {
                return Some((*first, second));
            }
        }
    }
    None
}
