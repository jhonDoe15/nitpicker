//! The code javac writes after a `try` statement: what the instruction there does and which line it is on.
use super::super::super::Context;
use super::super::super::assign::reach::completes;
use super::super::super::classes::lines::{condition_line, statement_start};
use super::super::code::value_bytes;
use crate::engine::source::{children, named_children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

const LOOPS: &[&str] = &[
    "while_statement",
    "for_statement",
    "enhanced_for_statement",
    "do_statement",
];

pub(super) enum Next {
    /// Code that runs on, on a line.
    Lands(usize),
    /// A jump away: the line it has of its own and that of the code written after it.
    Jumps { own: Option<usize>, after: Option<usize> },
    /// A `return` without a value.
    Returns(usize),
    /// A value of one byte that is returned or thrown at once.
    Gives(usize),
    /// The code of each constructor, which the instance initializers are copied into.
    Constructs,
}

impl Next {
    pub(super) fn line(&self) -> Option<usize> {
        match self {
            Next::Lands(line) | Next::Returns(line) | Next::Gives(line) => Some(*line),
            Next::Jumps { own, after } => own.or(*after),
            Next::Constructs => None,
        }
    }
}

pub(super) fn clauses(tried: Node) -> Vec<Node> {
    children(tried)
        .into_iter()
        .filter(|part| part.kind() == "catch_clause")
        .collect()
}

/// The block of a `finally` that holds statements.
pub(super) fn finally(tried: Node) -> Option<Node> {
    children(tried)
        .into_iter()
        .find(|part| part.kind() == "finally_clause")
        .and_then(|clause| named_children(clause).into_iter().find(|part| part.kind() == "block"))
        .filter(|block| {
            named_children(*block)
                .iter()
                .any(|part| !part.kind().ends_with("comment"))
        })
}

pub(super) fn closing(context: &Context, node: Node) -> usize {
    context.line_at(node.end_byte().saturating_sub(1))
}

/// The first of the statements after `node` in the same block that makes code.
fn later<'t>(context: &Context, node: Node<'t>) -> Option<Node<'t>> {
    std::iter::successors(node.next_named_sibling(), Node::next_named_sibling)
        .take_while(|part| !matches!(part.kind(), "switch_block_statement_group" | "switch_rule"))
        .find(|part| part.kind() != "switch_label" && statement_start(context, *part).is_some())
}

fn statement(context: &Context, node: Node) -> Next {
    let line = statement_start(context, node).unwrap_or_else(|| context.line(node));
    match (node.kind(), node.named_child(0)) {
        ("return_statement", None) => Next::Returns(line),
        ("return_statement" | "throw_statement", Some(value)) if value_bytes(context, value) == 1 => Next::Gives(line),
        ("break_statement" | "continue_statement", _) => Next::Jumps {
            own: Some(line),
            after: written(context, node),
        },
        _ => Next::Lands(line),
    }
}

/// The code of the class's later initializers of the same kind, or the end of the method they are in.
fn initializer(context: &Context, member: Node, is_static: bool) -> Next {
    let end = closing(context, member);
    std::iter::successors(member.next_named_sibling(), Node::next_named_sibling)
        .find(|other| match other.kind() {
            "static_initializer" => is_static,
            "block" => !is_static,
            "field_declaration" => {
                has_modifier(*other, "static") == is_static
                    && crate::java::helpers::declarators(*other)
                        .iter()
                        .any(|declarator| declarator.child_by_field_name("value").is_some())
            }
            _ => false,
        })
        .map_or(
            if is_static {
                Next::Returns(end)
            } else {
                Next::Constructs
            },
            |other| Next::Lands(context.line(other)),
        )
}

/// The code after a part of a `try` statement.
fn in_try(context: &Context, part: Node, tried: Node) -> Next {
    if part.kind() == "finally_clause" {
        return next(context, tried);
    }
    if let Some(line) = finally(tried).and_then(|block| statement_start(context, block)) {
        return Next::Lands(line);
    }
    let clauses = clauses(tried);
    let at = clauses.iter().position(|clause| clause.id() == part.id());
    if tried.kind() == "try_with_resources_statement" && at.is_none() {
        return Next::Lands(closing(context, part));
    }
    let end = Some(closing(context, tried));
    let over = Next::Jumps { own: end, after: end };
    match clauses.get(at.map_or(0, |at| at + 1)) {
        Some(_) => over,
        None => match next(context, tried) {
            Next::Jumps { own: None, .. } => over,
            other => other,
        },
    }
}

/// The code after the body of a loop.
fn in_loop(context: &Context, body: Node, looping: Node) -> Next {
    let back = || Next::Jumps {
        own: None,
        after: written(context, looping),
    };
    match looping.kind() {
        "for_statement" => looping
            .child_by_field_name("update")
            .map_or_else(back, |update| Next::Lands(context.line(update))),
        "enhanced_for_statement" => {
            let array = looping
                .child_by_field_name("value")
                .and_then(|value| context.resolver.type_of(value))
                .is_some_and(|kind| matches!(kind, Type::Array(_)));
            Next::Lands(if array {
                context.line(looping)
            } else {
                closing(context, body)
            })
        }
        "do_statement" => match looping.child_by_field_name("condition").map(unwrap) {
            Some(condition) if super::super::super::folds::fixed(context, Some(condition)).is_none() => {
                Next::Lands(condition_line(context, condition))
            }
            _ => back(),
        },
        _ => back(),
    }
}

/// The next case of a `switch`.
fn following(group: Node) -> Option<Node> {
    std::iter::successors(group.next_named_sibling(), Node::next_named_sibling).find(|part| part.kind() == group.kind())
}

/// The line of the code written after a statement, which the statement need not run on into: none after an endless
/// loop at the end of a method.
fn written(context: &Context, node: Node) -> Option<usize> {
    if completes(context, node) {
        return next(context, node).line();
    }
    let holder = parent(node)?;
    let own = match holder.kind() {
        "if_statement" => holder
            .child_by_field_name("alternative")
            .filter(|other| other.id() != node.id())
            .and_then(|other| statement_start(context, other)),
        "switch_block" => following(node).and_then(|after| first(context, after)),
        "try_statement" | "try_with_resources_statement" | "catch_clause" => {
            let tried = if holder.kind() == "catch_clause" {
                parent(holder)?
            } else {
                holder
            };
            clauses(tried)
                .into_iter()
                .find(|clause| clause.start_byte() >= node.end_byte())
                .map(|clause| context.line(clause))
        }
        "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body" => return None,
        _ => None,
    };
    own.or_else(|| written(context, holder))
}

/// The code javac writes after a statement or a part of one.
pub(super) fn next(context: &Context, node: Node) -> Next {
    let Some(holder) = parent(node) else {
        return Next::Lands(usize::MAX);
    };
    match holder.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" => match later(context, node) {
            Some(after) => statement(context, after),
            None => next(context, holder),
        },
        "switch_block" => match following(node) {
            Some(after) if node.kind() == "switch_rule" => Next::Jumps {
                own: None,
                after: first(context, after),
            },
            Some(after) => first(context, after).map_or_else(|| next(context, after), Next::Lands),
            None => next(context, holder),
        },
        "if_statement" => {
            let other = holder
                .child_by_field_name("alternative")
                .filter(|other| other.id() != node.id());
            match other {
                Some(other) => Next::Jumps {
                    own: None,
                    after: statement_start(context, other).or_else(|| next(context, holder).line()),
                },
                None => next(context, holder),
            }
        }
        kind if LOOPS.contains(&kind) => in_loop(context, node, holder),
        "labeled_statement" | "switch_expression" | "switch_statement" | "switch_rule" | "catch_clause"
        | "finally_clause" => next(context, holder),
        "synchronized_statement" => Next::Lands(closing(context, node)),
        "try_statement" | "try_with_resources_statement" => in_try(context, node, holder),
        "method_declaration" | "constructor_declaration" | "lambda_expression" => Next::Returns(closing(context, node)),
        "compact_constructor_declaration" => {
            let end = closing(context, node);
            let stores = parent(holder)
                .and_then(parent)
                .and_then(|record| record.child_by_field_name("parameters"))
                .is_some_and(|list| list.named_child_count() > 0);
            if stores { Next::Lands(end) } else { Next::Returns(end) }
        }
        "static_initializer" => initializer(context, holder, true),
        "class_body" | "enum_body_declarations" => initializer(context, node, false),
        _ => Next::Lands(usize::MAX),
    }
}

/// The first line of the code of a switch's case.
fn first(context: &Context, group: Node) -> Option<usize> {
    named_children(group)
        .into_iter()
        .filter(|part| part.kind() != "switch_label")
        .find_map(|part| statement_start(context, part))
}

/// Whether a statement is the last of a loop's body.
pub(super) fn ends_loop(context: &Context, node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "block" => later(context, node).is_none() && ends_loop(context, holder),
        "if_statement" | "labeled_statement" => ends_loop(context, holder),
        kind => LOOPS.contains(&kind),
    }
}

/// Whether the code after a statement is a `break` without a label, or the statement is the last of a `switch`.
pub(super) fn ends_switch(context: &Context, node: Node) -> bool {
    let after = later(context, node);
    if let Some(after) = after {
        return after.kind() == "break_statement" && after.named_child_count() == 0;
    }
    parent(node).is_some_and(|holder| match holder.kind() {
        "block" | "if_statement" => ends_switch(context, holder),
        "switch_block_statement_group" => following(holder).is_none(),
        "switch_rule" => true,
        _ => false,
    })
}

/// The first line of the code of a constructor after the initializers.
pub(super) fn constructor_line(context: &Context, constructor: Node) -> Option<usize> {
    let body = constructor.child_by_field_name("body")?;
    named_children(body)
        .into_iter()
        .filter(|part| part.kind() != "explicit_constructor_invocation")
        .find_map(|part| statement_start(context, part))
        .or(Some(closing(context, body)))
}
