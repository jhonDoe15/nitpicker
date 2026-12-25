//! The case edits of `RefactorSwitch`'s fixes: each case's right-hand side printed again for the return switch or the
//! assignment switch, a `default` an enum makes needless removed, and `;` after the switch. The message shows only the
//! first changed line, which these edits change when a case starts on the switch's first line.
use super::Context;
use super::fixes::Fix;
use super::reach::{is_default, rule_body};
use super::switch_cases::{labels, statements_of};
use super::switch_fixes::{assignment_of, value_of};
use crate::engine::source::{children, named_children, parent, walk};
use tree_sitter::Node;

fn is_comment(node: Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// `computeOrphanedComments`, rendered: the comments inside `outer` that do not touch `printed`.
fn orphans(context: &Context, body: Node, outer: (usize, usize), printed: (usize, usize)) -> String {
    let mut found = Vec::new();
    walk(body, |node| {
        let (start, end) = (node.start_byte(), node.end_byte());
        if is_comment(node) && outer.0 <= start && end <= outer.1 && !(start.max(printed.0) <= end.min(printed.1)) {
            found.push(context.text(node).to_string());
        }
    });
    let rendered = found.join("\n");
    if rendered.is_empty() {
        rendered
    } else {
        format!("\n{rendered}\n")
    }
}

/// `NullDefaultKind` of a case that holds `default`: `case null, default` or a plain `default`.
fn null_and_default(case: Node) -> bool {
    labels(case)
        .into_iter()
        .any(|label| named_children(label).iter().any(|part| part.kind() == "null_literal"))
}

fn range(node: Node) -> (usize, usize) {
    (node.start_byte(), node.end_byte())
}

/// The scope a `return` leaves: the nearest method, lambda or class body between it and the switch, or the switch.
fn returns_from_switch(statement: Node, switch: Node) -> bool {
    let mut above = parent(statement);
    while let Some(at) = above {
        if at.id() == switch.id() {
            return true;
        }
        if matches!(
            at.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body"
        ) {
            return false;
        }
        above = parent(at);
    }
    false
}

/// `transformCaseForReturnSwitch`.
fn return_case(context: &Context, switch: Node, case: Node, removes_default: bool, fix: Fix) -> Option<Fix> {
    let body = rule_body(case)?;
    let statements = statements_of(case);
    let null_default = removes_default && null_and_default(case);
    if let [statement] = statements[..] {
        let printed = match statement.kind() {
            "return_statement" => value_of(statement)?,
            "throw_statement" => statement,
            _ => return Some(fix),
        };
        let mut text = orphans(context, body, range(body), range(printed));
        text.push_str(context.text(printed));
        if statement.kind() == "return_statement" {
            text.push(';');
        }
        return Some(if null_default {
            fix.and(case.start_byte(), case.end_byte(), format!("case null -> {text}"))
        } else {
            fix.and(body.start_byte(), body.end_byte(), text)
        });
    }
    let mut fix = fix;
    let mut at = body;
    while at.kind() == "block" {
        let inner: Vec<Node> = named_children(at)
            .into_iter()
            .filter(|part| !is_comment(*part))
            .collect();
        let [only] = inner[..] else { break };
        if only.kind() != "block" || children(at).iter().any(|part| part.kind() == ";") {
            break;
        }
        fix = fix
            .delete(at.start_byte(), at.start_byte() + 1)
            .delete(at.end_byte() - 1, at.end_byte());
        at = only;
    }
    let mut yields = Vec::new();
    walk(case, |node| {
        if node.kind() == "return_statement" && returns_from_switch(node, switch) {
            yields.push(node);
        }
    });
    for statement in yields {
        let value = value_of(statement)?;
        fix = fix.and(
            statement.start_byte(),
            statement.end_byte(),
            format!("yield {};", context.text(value)),
        );
    }
    if null_default {
        fix = fix.and(case.start_byte(), body.start_byte(), "case null -> ");
    }
    Some(fix)
}

/// The case edits of the assignment switch: each right-hand side becomes the assigned value or the `throw`.
fn assignment_case(context: &Context, case: Node, removes_default: bool, fix: Fix) -> Option<Fix> {
    let body = rule_body(case)?;
    let statements = statements_of(case);
    let statement = *statements.first()?;
    let printed = match assignment_of(context, statement) {
        Some(_) => value_of(statement)?.child_by_field_name("right")?,
        None if statement.kind() == "throw_statement" => statement,
        None => return None,
    };
    let mut text = orphans(context, body, range(statement), range(printed));
    text.push_str(context.text(printed));
    if statement.kind() != "throw_statement" {
        text.push(';');
    }
    Some(if removes_default && null_and_default(case) {
        fix.and(case.start_byte(), case.end_byte(), format!("case null -> {text}"))
    } else {
        fix.and(body.start_byte(), body.end_byte(), text)
    })
}

/// Adds the case edits and the `;` after the switch to a fix that starts the return or assignment switch.
pub(super) fn with_cases(
    context: &Context,
    switch: Node,
    cases: &[Node],
    returning: bool,
    removes_default: bool,
    mut fix: Fix,
) -> Option<Fix> {
    for case in cases {
        let plain_default = is_default(context, *case) && !null_and_default(*case);
        if removes_default && plain_default {
            fix = fix.delete(case.start_byte(), case.end_byte());
            continue;
        }
        fix = if returning {
            return_case(context, switch, *case, removes_default, fix)?
        } else {
            assignment_case(context, *case, removes_default, fix)?
        };
    }
    Some(fix.insert(switch.end_byte(), ";"))
}
