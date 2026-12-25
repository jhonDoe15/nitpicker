//! `limits/flushed-lists.mts`: a list that the loop filling it waits for and empties each time it reaches a size.
use super::parts::enclosing_loop_statement;
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node, member_name, skipped};
use crate::typescript::rules::lookups::fixed::Fixed;
use crate::typescript::rules::runtime::walk::walk;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashMap;

const COMPARISONS: [&str; 6] = [">", ">=", "<", "<=", "===", "=="];
const EQUALS: [&str; 2] = ["===", "=="];
const DIFFERS: [&str; 2] = ["!==", "!="];
const STARTED_WORK: [&str; 5] = ["splice", "map", "slice", "concat", "values"];

/// The nodes below `root` that run with it: functions are kept, their insides are not.
fn within(root: Node) -> Vec<Node> {
    walk(root, |node| is_function_node(node))
}

fn is_size_of(node: Node, list: &str) -> bool {
    node.is("MemberExpression")
        && member_name(node).as_deref() == Some("length")
        && is_identifier(node.node("object"), list)
}

fn compares_size<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>, list: &str) -> bool {
    if !node.is("BinaryExpression")
        || !node
            .text("operator")
            .is_some_and(|operator| COMPARISONS.contains(&operator.as_ref()))
    {
        return false;
    }
    let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
        return false;
    };
    let reads = |side: Node<'v>| within(side).into_iter().any(|part| is_size_of(part, list));
    let (in_left, in_right) = (reads(left), reads(right));
    in_left != in_right && fixed.count_of(Some(if in_left { right } else { left }))
}

fn is_race(node: Node) -> bool {
    let callee = Some(skipped(node))
        .filter(|target| target.is("CallExpression"))
        .and_then(|target| target.node("callee"));
    callee.is_some_and(|callee| {
        callee.is("MemberExpression")
            && is_identifier(callee.node("object"), "Promise")
            && matches!(member_name(callee).as_deref(), Some("race" | "any"))
    })
}

fn is_whole_list(node: Node, list: &str) -> bool {
    let member = node.parent().filter(|parent| parent.is("MemberExpression"));
    let started = |member: Node| {
        member.node("object") == Some(node)
            && member_name(member).is_some_and(|name| STARTED_WORK.contains(&name.as_str()))
    };
    is_identifier(Some(node), list) && member.is_none_or(started)
}

fn waits_for(node: Node, list: &str) -> bool {
    let argument = node
        .node("argument")
        .filter(|argument| node.is("AwaitExpression") && !is_race(*argument));
    argument.is_some_and(|argument| {
        walk(argument, |_| false)
            .into_iter()
            .any(|part| is_whole_list(part, list))
    })
}

fn is_zero(node: Option<Node>) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Number(0.0))
}

fn empties(node: Node, list: &str) -> bool {
    if node.is("AssignmentExpression") {
        let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
            return false;
        };
        let emptied = right.is("ArrayExpression") && right.list("elements").is_empty();
        return if is_identifier(Some(left), list) {
            emptied
        } else {
            is_size_of(left, list) && is_zero(Some(right))
        };
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
    let splices = callee.is_some_and(|callee| {
        is_identifier(callee.node("object"), list) && member_name(callee).as_deref() == Some("splice")
    });
    let arguments = node.nodes("arguments");
    splices && is_zero(arguments.first().copied()) && arguments.get(1).is_none_or(|count| is_size_of(*count, list))
}

fn is_below_size<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>, list: &str) -> bool {
    let (Some(left), Some(right), Some(operator)) = (node.node("left"), node.node("right"), node.text("operator"))
    else {
        return false;
    };
    let (size, most, below) = if is_size_of(left, list) {
        (left, right, ["<", "<="])
    } else {
        (right, left, [">", ">="])
    };
    node.is("BinaryExpression")
        && is_size_of(size, list)
        && below.contains(&operator.as_ref())
        && fixed.count_of(Some(most))
}

fn counts(node: Node, name: &str) -> bool {
    let operator = node.text("operator");
    if node.is("UpdateExpression") {
        return operator.as_deref() == Some("++") && is_identifier(node.node("argument"), name);
    }
    let by_one = node
        .node("right")
        .is_some_and(|right| right.is("Literal") && right.get("value") == Value::Number(1.0));
    node.is("AssignmentExpression")
        && operator.as_deref() == Some("+=")
        && is_identifier(node.node("left"), name)
        && by_one
}

/// A number that grows by one each round: a counter of the loop, or the length of the list.
fn is_counter(node: Node, list: &str, lp: Node) -> bool {
    match node.kind() {
        "BinaryExpression" => {
            node.text("operator").as_deref() == Some("+")
                && node.node("left").is_some_and(|left| is_counter(left, list, lp))
        }
        "MemberExpression" => is_size_of(node, list),
        "Identifier" => node
            .name()
            .is_some_and(|name| walk(lp, |_| false).into_iter().any(|part| counts(part, &name))),
        _ => false,
    }
}

fn is_every_nth<'v>(
    fixed: &Fixed<'_, '_, '_, 'v>,
    node: Node<'v>,
    (list, lp): (&str, Node<'v>),
    operators: [&str; 2],
) -> bool {
    let compares = node.is("BinaryExpression")
        && node
            .text("operator")
            .is_some_and(|operator| operators.contains(&operator.as_ref()));
    let Some(remainder) = node.node("left").filter(|left| compares && left.is("BinaryExpression")) else {
        return false;
    };
    let counter = remainder.node("left").is_some_and(|left| is_counter(left, list, lp));
    remainder.text("operator").as_deref() == Some("%")
        && counter
        && fixed.count_of(remainder.node("right"))
        && fixed.count_of(node.node("right"))
}

fn flushes(statements: Vec<Node>, list: &str) -> bool {
    let nodes: Vec<Node> = statements.into_iter().flat_map(within).collect();
    nodes.iter().any(|part| waits_for(*part, list)) && nodes.iter().any(|part| empties(*part, list))
}

fn only_continues(node: Node) -> bool {
    let statements = if node.is("BlockStatement") {
        node.nodes("body")
    } else {
        vec![node]
    };
    statements.len() == 1 && statements[0].is("ContinueStatement")
}

/// `if (list.length < 8) continue;` before the wait that empties the list.
fn skips_until_full<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>, (list, lp): (&str, Node<'v>)) -> bool {
    let (Some(parent), Some(test), Some(consequent)) = (node.parent(), node.node("test"), node.node("consequent"))
    else {
        return false;
    };
    if !parent.is("BlockStatement") || !only_continues(consequent) {
        return false;
    }
    let after = parent
        .nodes("body")
        .into_iter()
        .skip_while(|statement| *statement != node)
        .skip(1)
        .collect();
    (is_below_size(fixed, test, list) || is_every_nth(fixed, test, (list, lp), DIFFERS)) && flushes(after, list)
}

fn is_flush<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>, (list, lp): (&str, Node<'v>)) -> bool {
    let (Some(test), Some(consequent)) = (node.node("test"), node.node("consequent")) else {
        return false;
    };
    if !node.is("IfStatement") {
        return false;
    }
    let full = within(test)
        .into_iter()
        .any(|part| compares_size(fixed, part, list) || is_every_nth(fixed, part, (list, lp), EQUALS));
    (full && flushes(vec![consequent], list)) || skips_until_full(fixed, node, (list, lp))
}

/// `flushCheck`: whether the loop around a use of a list keeps the list short, remembered for each loop.
pub struct FlushCheck<'e, 's, 'a, 'v> {
    env: &'e Env<'s, 'a, 'v>,
    answers: HashMap<u32, bool>,
}

impl<'e, 's, 'a, 'v> FlushCheck<'e, 's, 'a, 'v> {
    pub fn of(env: &'e Env<'s, 'a, 'v>) -> FlushCheck<'e, 's, 'a, 'v> {
        FlushCheck {
            env,
            answers: HashMap::new(),
        }
    }

    pub fn is_flushed(&mut self, name: Node<'v>) -> bool {
        let (Some(lp), Some(list)) = (enclosing_loop_statement(name), name.name()) else {
            return false;
        };
        let fixed = Fixed { env: self.env };
        *self
            .answers
            .entry(lp.start())
            .or_insert_with(|| within(lp).into_iter().any(|node| is_flush(&fixed, node, (&list, lp))))
    }
}
