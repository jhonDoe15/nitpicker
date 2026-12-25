//! `==` and `!=` on two objects that are meant as identity, which ReferenceEquality and BoxedPrimitiveEquality skip:
//! the fast path before a value test of the same pair, and the branch where one of the pair is known to be null.
use super::Context;
use super::equality::{pair_matches, reassigned};
use super::operators::operator;
use super::parts::arguments;
use crate::engine::source::parent;
use crate::java::javac::locals::Found;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

fn operator_text<'c>(context: &'c Context, node: Node) -> &'c str {
    operator(node).map_or("", |op| context.text(op))
}

/// Whether a call compares the same two operands by value, in either order: `Some(true)` for an equality test
/// (`a.equals(b)`, `Objects.equals(a, b)`), `Some(false)` for an ordering (`a.compareTo(b)`, `Long.compare(a, b)`).
fn compares_pair<'t>(context: &Context<'t>, call: Node<'t>, lhs: Node<'t>, rhs: Node<'t>) -> Option<bool> {
    let call = unwrap(call);
    if call.kind() != "method_invocation" {
        return None;
    }
    let name = super::parts::name_text(context, call);
    let args = arguments(call);
    let matched = match (call.child_by_field_name("object"), args.as_slice()) {
        (Some(receiver), [only]) if matches!(name, "equals" | "compareTo") => {
            pair_matches(context, unwrap(receiver), unwrap(*only), lhs, rhs)
        }
        (_, [first, second]) if matches!(name, "equals" | "equal" | "compare") => {
            pair_matches(context, unwrap(*first), unwrap(*second), lhs, rhs)
        }
        _ => false,
    };
    matched.then_some(matches!(name, "equals" | "equal"))
}

/// Whether an expression tests the pair for value equality (`a.equals(b)`, `Objects.equals(a, b)`,
/// `a.compareTo(b) == 0`), or for inequality when `negated` (`!a.equals(b)`, `a.compareTo(b) != 0`). An ordering
/// such as `a.compareTo(b) < 0` is no value test: the `==` next to it carries the equal case alone.
fn value_test<'t>(context: &Context<'t>, expr: Node<'t>, lhs: Node<'t>, rhs: Node<'t>, negated: bool) -> bool {
    let expr = unwrap(expr);
    let zero = |side: Node| unwrap(side).kind() == "decimal_integer_literal" && context.text(unwrap(side)) == "0";
    let ordering = |side: Node| compares_pair(context, side, lhs, rhs) == Some(false);
    match expr.kind() {
        "method_invocation" => !negated && compares_pair(context, expr, lhs, rhs) == Some(true),
        "unary_expression" => {
            negated
                && operator_text(context, expr) == "!"
                && expr
                    .child_by_field_name("operand")
                    .is_some_and(|inner| value_test(context, inner, lhs, rhs, false))
        }
        "binary_expression" => {
            let (Some(left), Some(right)) = (expr.child_by_field_name("left"), expr.child_by_field_name("right"))
            else {
                return false;
            };
            operator_text(context, expr) == if negated { "!=" } else { "==" }
                && ((ordering(left) && zero(right)) || (zero(left) && ordering(right)))
        }
        _ => false,
    }
}

/// The operands of a chain of one logical operator (`a || b || (c || d)`), through parentheses.
fn joined<'t>(context: &Context<'t>, node: Node<'t>, joiner: &str, out: &mut Vec<Node<'t>>) {
    let node = unwrap(node);
    match (node.child_by_field_name("left"), node.child_by_field_name("right")) {
        (Some(left), Some(right)) if node.kind() == "binary_expression" && operator_text(context, node) == joiner => {
            joined(context, left, joiner, out);
            joined(context, right, joiner, out);
        }
        _ => out.push(node),
    }
}

/// Whether `a == b` is OR'ed with a value test of the pair (`a == b || a.equals(b)`, also when the test is guarded by
/// null tests of the pair alone: `a == b || (a != null && a.compareTo(b) == 0)`), or `a != b` AND'ed with a value
/// inequality of it.
fn fast_path<'t>(context: &Context<'t>, node: Node<'t>, lhs: Node<'t>, rhs: Node<'t>) -> bool {
    let negated = operator_text(context, node) == "!=";
    let (joiner, guard) = if negated { ("&&", "||") } else { ("||", "&&") };
    let mut top = node;
    while let Some(above) = parent(top).filter(|above| {
        above.kind() == "parenthesized_expression"
            || (above.kind() == "binary_expression" && operator_text(context, *above) == joiner)
    }) {
        top = above;
    }
    let mut operands = Vec::new();
    joined(context, top, joiner, &mut operands);
    operands
        .into_iter()
        .filter(|operand| operand.id() != node.id())
        .any(|operand| {
            let mut guarded = Vec::new();
            joined(context, operand, guard, &mut guarded);
            let tests = |part: &Node<'t>| value_test(context, *part, lhs, rhs, negated);
            guarded.iter().any(tests)
                && guarded
                    .iter()
                    .all(|part| tests(part) || null_guard(context, *part, lhs, rhs, negated))
        })
}

/// Whether a guard next to the value test only keeps it from a null of the pair: `a != null` (or `a == null` OR'ed
/// before a value inequality). Any other condition can skip the value test, and then the `==` decides alone.
fn null_guard<'t>(context: &Context<'t>, part: Node<'t>, lhs: Node<'t>, rhs: Node<'t>, negated: bool) -> bool {
    let part = unwrap(part);
    let (Some(left), Some(right)) = (
        part.child_by_field_name("left").map(unwrap),
        part.child_by_field_name("right").map(unwrap),
    ) else {
        return false;
    };
    let operand = match (left.kind(), right.kind()) {
        (_, "null_literal") => left,
        ("null_literal", _) => right,
        _ => return false,
    };
    let pair = |side: Node<'t>| super::symbol_key::same_symbol(context, operand, side);
    part.kind() == "binary_expression"
        && operator_text(context, part) == if negated { "==" } else { "!=" }
        && (pair(lhs) || pair(rhs))
}

/// The operand of `x == null` or `null == x`; `x != null` tells nothing about which side is null.
fn null_tested<'t>(context: &Context<'t>, node: Node<'t>) -> Option<Node<'t>> {
    let node = unwrap(node);
    let (left, right) = (
        unwrap(node.child_by_field_name("left")?),
        unwrap(node.child_by_field_name("right")?),
    );
    if node.kind() != "binary_expression" || operator_text(context, node) != "==" {
        return None;
    }
    match (left.kind(), right.kind()) {
        (_, "null_literal") => Some(left),
        ("null_literal", _) => Some(right),
        _ => None,
    }
}

/// Whether an operand names a local variable or parameter: a field or a call may hold another value by the time the
/// comparison runs.
fn local<'t>(context: &Context<'t>, operand: Node<'t>) -> bool {
    operand.kind() == "identifier"
        && matches!(
            crate::java::javac::locals::declaration(context.resolver, context.scopes(), operand, context.text(operand)),
            Some(Found::Local(_))
        )
}

/// Whether a condition is `a == null || b == null` for the pair, so one of them is null in the branch it guards.
fn either_null<'t>(context: &Context<'t>, condition: Node<'t>, lhs: Node<'t>, rhs: Node<'t>) -> bool {
    let condition = unwrap(condition);
    if condition.kind() != "binary_expression" || operator_text(context, condition) != "||" {
        return false;
    }
    let tested = |side: &str| {
        condition
            .child_by_field_name(side)
            .and_then(|side| null_tested(context, side))
    };
    matches!((tested("left"), tested("right")), (Some(first), Some(second)) if pair_matches(context, first, second, lhs, rhs))
}

/// Whether `==` or `!=` on two objects is meant as identity: the fast path before a value test of the same pair, or
/// the branch an `if` or `?:` takes when one of the pair is null (`if (a == null || b == null) return a != b;`), where
/// it only tells which one.
pub fn deliberate_identity<'t>(context: &Context<'t>, node: Node<'t>) -> bool {
    let (Some(lhs), Some(rhs)) = (
        node.child_by_field_name("left").map(unwrap),
        node.child_by_field_name("right").map(unwrap),
    ) else {
        return false;
    };
    let mut backed = fast_path(context, node, lhs, rhs);
    let mut inner = node;
    while let Some(above) =
        parent(inner).filter(|above| !matches!(above.kind(), "method_declaration" | "lambda_expression" | "class_body"))
    {
        let branch = matches!(above.kind(), "if_statement" | "ternary_expression")
            && above
                .child_by_field_name("consequence")
                .is_some_and(|taken| taken.id() == inner.id());
        let fixed = |side: Node<'t>| local(context, side) && !reassigned(context, inner, side);
        backed |= branch
            && fixed(lhs)
            && fixed(rhs)
            && above
                .child_by_field_name("condition")
                .is_some_and(|condition| either_null(context, condition, lhs, rhs));
        inner = above;
    }
    backed
}
