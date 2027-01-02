//! The last range of the exception table a `catch` covers, when no code in it jumps forward or tests a number or a
//! boolean: tests against `null` in an `if`, and loops, are the jumps SpotBugs reads past.
use super::super::super::assign::reach::completes;
use super::super::super::{Context, folds};
use super::super::code::ranges;
use super::super::jumps::makes_nothing;
use super::super::resources;
use crate::engine::source::{named_children, parent};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

/// The bytes of the last range; none when the `try` ends with a `return`, which leaves no code after it.
pub(super) fn last(context: &Context, tried: Node) -> Option<usize> {
    let body = tried.child_by_field_name("body")?;
    let (bytes, start, end) = ranges(context, tried).pop()?;
    let one = tried.kind() != "try_with_resources_statement" || !handles(context, tried);
    let list = tried.child_by_field_name("resources");
    let clear = one && list.is_none_or(|list| !jumps(context, list, start));
    (clear && end == body.end_byte() && !jumps(context, body, start)).then_some(bytes)
}

/// Whether a condition is made of tests against `null` only.
fn null_tests(context: &Context, condition: Node) -> bool {
    let condition = unwrap(condition);
    let field = |name: &str| condition.child_by_field_name(name);
    match condition.kind() {
        "binary_expression" => {
            let (Some(left), Some(right)) = (field("left"), field("right")) else {
                return false;
            };
            match field("operator").map_or("", |operator| context.text(operator)) {
                "&&" | "||" => null_tests(context, left) && null_tests(context, right),
                "==" | "!=" => [left, right].iter().any(|side| unwrap(*side).kind() == "null_literal"),
                _ => false,
            }
        }
        "unary_expression" => field("operand").is_some_and(|operand| null_tests(context, operand)),
        _ => false,
    }
}

/// Whether a condition compiles to a jump SpotBugs stops at, apart from the values it compares.
fn stops(context: &Context, condition: Option<Node>, start: usize) -> bool {
    let Some(condition) = condition.filter(|condition| condition.start_byte() >= start) else {
        return false;
    };
    if folds::fixed(context, Some(condition)).is_some() {
        return false;
    }
    !null_tests(context, condition) || operands(condition).into_iter().any(|part| jumps(context, part, start))
}

/// What the tests of a condition compare.
fn operands(condition: Node) -> Vec<Node> {
    let condition = unwrap(condition);
    let joined = matches!(condition.kind(), "unary_expression")
        || (condition.kind() == "binary_expression"
            && named_children(condition)
                .into_iter()
                .any(|part| matches!(unwrap(part).kind(), "binary_expression" | "unary_expression")));
    if joined {
        named_children(condition).into_iter().flat_map(operands).collect()
    } else {
        named_children(condition)
    }
}

/// Whether a try-with-resources has a handler of its own: not one with a single resource and no code in its block.
fn handles(context: &Context, tried: Node) -> bool {
    let body = tried.child_by_field_name("body");
    resources::of(tried).len() > 1 || body.is_some_and(|body| !makes_nothing(context, body))
}

/// Whether the `continue` goes back to the start of its loop.
fn goes_back(jump: Node) -> bool {
    let mut around = parent(jump);
    while let Some(node) = around {
        match node.kind() {
            "while_statement" => return jump.named_child_count() == 0,
            "for_statement" => return jump.named_child_count() == 0 && node.child_by_field_name("update").is_none(),
            "do_statement" | "enhanced_for_statement" | "class_body" | "lambda_expression" => return false,
            _ => around = parent(node),
        }
    }
    false
}

/// Whether a `break` is the end of a loop without a condition, which javac writes no jump inside the loop for.
fn ends(context: &Context, jump: Node) -> bool {
    let mut at = jump;
    while let Some(holder) = parent(at) {
        let last = || at.next_named_sibling().is_none();
        match holder.kind() {
            "block" if last() => at = holder,
            "if_statement" if holder.child_by_field_name("alternative").is_none() => at = holder,
            "labeled_statement" => return jump.named_child_count() == 1,
            "do_statement" => return jump.named_child_count() == 0,
            "while_statement" => {
                return folds::fixed(context, holder.child_by_field_name("condition")) == Some(true);
            }
            "for_statement" => {
                let field = |name: &str| holder.child_by_field_name(name);
                return field("condition").is_none() && field("update").is_none();
            }
            _ => return false,
        }
    }
    false
}

/// Whether the code of a node after `start` holds a jump SpotBugs stops at.
fn jumps(context: &Context, node: Node, start: usize) -> bool {
    if node.end_byte() <= start {
        return false;
    }
    let field = |name: &str| node.child_by_field_name(name);
    let inside = |skipped: Option<Node>| {
        named_children(node)
            .into_iter()
            .filter(|part| Some(part.id()) != skipped.map(|skipped| skipped.id()))
            .any(|part| jumps(context, part, start))
    };
    let begins = node.start_byte() >= start;
    match node.kind() {
        "lambda_expression" | "class_body" | "class_declaration" | "record_declaration" => false,
        "if_statement" => {
            let over = field("alternative").is_some()
                && field("consequence").is_some_and(|then| then.end_byte() > start && completes(context, then));
            over || stops(context, field("condition"), start) || inside(field("condition"))
        }
        "while_statement" | "do_statement" | "for_statement" => {
            stops(context, field("condition"), start) || inside(field("condition"))
        }
        "enhanced_for_statement" => begins || inside(None),
        "ternary_expression" => begins && folds::fixed(context, field("condition")).is_none() || inside(None),
        "binary_expression" => {
            let operator = field("operator").map_or("", |operator| context.text(operator));
            let tests = matches!(operator, "&&" | "||" | "==" | "!=" | "<" | ">" | "<=" | ">=");
            (tests && folds::fixed(context, Some(node)).is_none()) || inside(None)
        }
        "unary_expression" => {
            let not = field("operator").is_some_and(|operator| context.text(operator) == "!");
            (not && folds::fixed(context, Some(node)).is_none()) || inside(None)
        }
        "continue_statement" => !goes_back(node),
        "break_statement" => !ends(context, node),
        "assert_statement" | "switch_statement" | "switch_expression" if begins => true,
        "yield_statement" => true,
        "try_with_resources_statement" => handles(context, node) || inside(None),
        "synchronized_statement" => field("body").is_none_or(|body| completes(context, body)) || inside(None),
        "try_statement" => {
            let mut blocks: Vec<Node> = field("body").into_iter().collect();
            let clauses = super::follow::clauses(node);
            let handlers = clauses.iter().filter_map(|clause| clause.child_by_field_name("body"));
            blocks.extend(handlers);
            let finally = super::follow::finally(node).is_some();
            let count = blocks.len() - usize::from(!finally);
            blocks[..count]
                .iter()
                .any(|block| block.end_byte() > start && completes(context, *block))
                || inside(None)
        }
        _ => inside(None),
    }
}
