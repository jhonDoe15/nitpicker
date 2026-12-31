//! SpotBugs' FindPuzzlers and the comparison rule of its MethodReturnCheck, measured on test code: numbers computed
//! another way than the line reads. `odd` holds the oddness check, `shifts` the shift patterns, `average` the
//! average used as an index, `compared` what a `compareTo` returns, `slips` an increment or a month lost and
//! `entries` map entries that are kept. Each is reported once per method and message, `entries` once per line too.
mod average;
mod compared;
mod entries;
mod odd;
mod shifts;
mod signs;
mod slips;

use super::Context;
use super::dumb::found::{Findings, Found};
use super::dumb::numbers::values::{binary_operator, fixed_local, local, operator, primitive, whole};
use super::idioms::Compiled;
use super::taint::lines::after;
use crate::java::types::expr::unwrap;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    average::PATTERN,
    compared::NEGATED,
    compared::SPECIFIC,
    entries::PATTERN,
    odd::PATTERN,
    shifts::ADDED,
    shifts::NARROWED,
    slips::INCREMENT,
    slips::MONTH,
];

/// The whole number javac writes as a constant at this place; a local that is not `final` is loaded instead.
fn written(context: &Context, node: Node) -> Option<i64> {
    let inner = unwrap(node);
    if local(context, inner) && fixed_local(context, inner).is_none() {
        return None;
    }
    whole(context, inner)
}

fn side<'a>(node: Node<'a>, name: &str) -> Option<Node<'a>> {
    node.child_by_field_name(name).map(unwrap)
}

/// An expression past parentheses and casts to `int`.
fn uncast<'a>(context: &Context, node: Node<'a>) -> Node<'a> {
    let mut node = unwrap(node);
    while node.kind() == "cast_expression" && primitive(context, node) == Some("int") {
        let Some(value) = side(node, "value") else { break };
        node = value;
    }
    node
}

/// The operands of a binary operation with this operator.
fn operation<'a>(context: &Context, node: Node<'a>, wanted: &str) -> Option<(Node<'a>, Node<'a>)> {
    (node.kind() == "binary_expression" && operator(context, node) == wanted)
        .then(|| Some((side(node, "left")?, side(node, "right")?)))
        .flatten()
}

/// Whether tests before a value may have left it nonnegative: only then are they followed.
pub fn guarded(context: &Context, nodes: &[Node]) -> bool {
    context.wants(&[odd::PATTERN, shifts::NARROWED])
        && nodes.iter().any(|node| {
            matches!(node.kind(), "binary_expression" | "assignment_expression")
                && match operator(context, *node) {
                    "%" => side(*node, "right").is_some_and(|by| whole(context, by) == Some(2)),
                    written => matches!(written, ">>>" | ">>>="),
                }
        })
        && nodes.iter().any(|node| {
            node.kind() == "binary_expression" && matches!(operator(context, *node), "<" | "<=" | ">" | ">=")
        })
}

/// What a check of one method works with.
pub struct Method<'m, 'a> {
    pub context: &'m Context<'a>,
    pub own: &'m str,
    pub label: &'m str,
    /// The ids of the operations whose left side the tests before them left nonnegative.
    pub narrowed: &'m HashSet<usize>,
    /// Whether the method halves anything, by `/` or `>>`.
    pub halves: bool,
}

impl<'m, 'a> Method<'m, 'a> {
    pub fn new(context: &'m Context<'a>, own: &'m str, method: &'m Compiled<'a>, narrowed: &'m HashSet<usize>) -> Self {
        Method {
            context,
            own,
            label: &method.label,
            narrowed,
            halves: context.wants(&[average::PATTERN])
                && method
                    .nodes
                    .iter()
                    .any(|node| matches!(binary_operator(context, *node), "/" | ">>")),
        }
    }

    fn found(&self, pattern: &'static str, node: Node<'a>, priority: u8, message: String) -> Found<'a> {
        Found {
            pattern,
            node,
            line: after(self.context, node),
            priority,
            message,
            place: None,
            arguments: vec![self.label.to_string()],
        }
    }
}

type Check = for<'m, 'n, 'a> fn(&'m Method<'n, 'a>, Node<'a>) -> Option<Found<'a>>;

const CHECKS: &[(&[&str], Check)] = &[
    (&[odd::PATTERN], odd::check),
    (&[shifts::ADDED, shifts::NARROWED], shifts::check),
    (&[average::PATTERN], average::check),
    (&[compared::NEGATED, compared::SPECIFIC], compared::check),
    (&[entries::PATTERN], entries::check),
    (&[slips::INCREMENT, slips::MONTH], slips::check),
];

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>, found: &mut Findings<'a>) {
    let kinds = [
        "binary_expression",
        "assignment_expression",
        "unary_expression",
        "cast_expression",
        "array_access",
        "method_invocation",
        "object_creation_expression",
    ];
    let context = method.context;
    if !kinds.contains(&node.kind()) {
        return;
    }
    for (_, check) in CHECKS.iter().filter(|(patterns, _)| context.wants(patterns)) {
        if let Some(one) = check(method, node).filter(|one| context.wants(&[one.pattern])) {
            let line = if one.pattern == entries::PATTERN {
                one.line.to_string()
            } else {
                String::new()
            };
            found.add_keyed(one, line);
        }
    }
}
