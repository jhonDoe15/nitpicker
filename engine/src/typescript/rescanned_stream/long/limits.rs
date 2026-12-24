//! A limit of at most a mebibyte, or one that the file does not show, keeps what is kept short.
use super::super::adds::Add;
use super::super::sources::{Sources, argument, method};
use super::length::{Lengths, is_relational, measures};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const SHORT: f64 = 1_048_576.0;
/// A smaller number is a flag or the size of a header, no limit on a message.
const LEAST: f64 = 64.0;
const MAX_DEPTH: usize = 4;
const LEAVING: [&str; 7] = ["destroy", "kill", "end", "close", "abort", "exit", "cancel"];

/// The number a bound is written as, when the file shows it.
fn value<'b>(sources: &Sources<'b>, bound: &'b Expression<'b>, depth: usize) -> Option<f64> {
    match bound.get_inner_expression() {
        Expression::NumericLiteral(literal) => Some(literal.value),
        Expression::BinaryExpression(sum) if depth < MAX_DEPTH => {
            let (left, right) = (value(sources, &sum.left, depth + 1)?, value(sources, &sum.right, depth + 1)?);
            match sum.operator {
                BinaryOperator::Addition => Some(left + right),
                BinaryOperator::Subtraction => Some(left - right),
                BinaryOperator::Multiplication => Some(left * right),
                BinaryOperator::Exponential => Some(left.powf(right)),
                BinaryOperator::ShiftLeft => Some(left * 2f64.powf(right)),
                _ => None,
            }
        }
        Expression::Identifier(name) if depth < MAX_DEPTH => {
            value(sources, sources.nodes.initializer(name)?, depth + 1)
        }
        _ => None,
    }
}

/// Throws, leaves, closes the source or cuts the kept text.
fn stops(sources: &Sources, add: &Add, branch: &Statement) -> bool {
    sources.nodes.within(branch.span()).any(|(_, kind)| match kind {
        AstKind::ReturnStatement(_) | AstKind::ThrowStatement(_) => true,
        AstKind::BreakStatement(_) | AstKind::ContinueStatement(_) => true,
        AstKind::CallExpression(call) => method(call).is_some_and(|(name, _)| LEAVING.contains(&name)),
        AstKind::AssignmentExpression(set) => sources.nodes.text(set.left.span()) == add.name,
        _ => false,
    })
}

/// Whether a condition says that something of the message is larger than a small bound.
fn exceeds<'b>(sources: &Sources<'b>, lengths: &Lengths, add: &Add, test: &'b Expression<'b>) -> bool {
    let compare = match test.get_inner_expression() {
        Expression::LogicalExpression(both) => {
            return exceeds(sources, lengths, add, &both.left) || exceeds(sources, lengths, add, &both.right);
        }
        Expression::BinaryExpression(compare) if is_relational(compare) => compare,
        _ => return false,
    };
    let (measured, bound) = match compare.operator {
        BinaryOperator::GreaterThan | BinaryOperator::GreaterEqualThan => (&compare.left, &compare.right),
        _ => (&compare.right, &compare.left),
    };
    let sized =
        measures(sources, measured, &add.place) || lengths.is_length(measured) || lengths.is_counter(sources, measured);
    let other = !measures(sources, bound, &add.place) && !lengths.is_length(bound);
    sized && other && value(sources, bound, 0).is_none_or(|bound| (LEAST..=SHORT).contains(&bound))
}

/// `kept = kept.slice(-4096)` keeps the last part only.
fn keeps_last<'b>(sources: &Sources<'b>, add: &Add, set: Span) -> bool {
    sources.nodes.within(set).any(|(_, kind)| {
        let AstKind::CallExpression(call) = kind else { return false };
        let Some(("slice" | "subarray" | "substring", object)) = method(call) else { return false };
        let Some(Expression::UnaryExpression(minus)) = argument(call, 0) else { return false };
        call.arguments.len() == 1
            && minus.operator == UnaryOperator::UnaryNegation
            && sources.is_whole(object, &add.place)
            && value(sources, &minus.argument, 0).is_none_or(|size| size <= SHORT)
    })
}

pub fn is_bounded<'b>(sources: &Sources<'b>, lengths: &Lengths, add: &Add) -> bool {
    sources.nodes.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::IfStatement(branch) => {
            exceeds(sources, lengths, add, &branch.test) && stops(sources, add, &branch.consequent)
        }
        AstKind::AssignmentExpression(set) => {
            sources.nodes.text(set.left.span()) == add.name && keeps_last(sources, add, set.right.span())
        }
        _ => false,
    })
}
