//! The priority SpotBugs gives a value that may be null where it is dereferenced or handed to a method that
//! dereferences it, as measured:
//! - Null on some path: medium when the null met the other values only straight out of a branch (see `ways`), high
//!   otherwise; high whatever the way when the test was of a field taken as possibly null (or a variable holding one).
//! - A field taken as possibly null: medium when it is dereferenced right where it is read the first time (a call
//!   without arguments on it, a read of one of its fields or its length, unboxing, iterating it); high when it was
//!   read before, kept in a variable, or something comes between the read and the dereference (arguments, an index,
//!   a store into one of its fields, a lock, a `switch` on a string), and when it is handed to a method.
//! - Medium for a dereference inside a `try` whose `catch` would see a `NullPointerException`, inside a `try` with
//!   resources, inside a `finally` block, and inside a `try` with only a `finally` that calls something when that
//!   `try` is the innermost (not for the test of `ends::tested`).
//! - Medium for a dereference past which the method can only end by throwing.
//! - Nothing at all for a dereference inside a `try` with a `catch` of `NullPointerException` itself.
use super::effects::{How, Unit};
use super::forward::{Flow, Kind, SOME_PATH, Site};
use super::paths::strip;
use crate::engine::source::{children, parent};
use tree_sitter::Node;

const CATCHING: &[&str] = &["NullPointerException", "RuntimeException", "Exception", "Throwable"];

pub fn of(unit: &Unit, flow: &Flow, site: &Site) -> u8 {
    let origin = &flow.origins[site.origin as usize];
    let high = if site.tag == SOME_PATH {
        origin.checked_nullable && matches!(origin.kind, Kind::Tested | Kind::TestedByCall) || !site.complex
    } else {
        let handed = site.how == How::Parameter;
        origin.kind != Kind::Field || handed || origin.node != strip(site.of).id() || !right_away(unit, site.of)
    };
    if high && !caught(unit, site.at) && !super::ends::thrown_only(unit, site.at) {
        1
    } else {
        2
    }
}

/// Whether the dereference of a value comes right after the value is read.
fn right_away(unit: &Unit, of: Node) -> bool {
    let mut value = of;
    while let Some(above) =
        parent(value).filter(|above| matches!(above.kind(), "parenthesized_expression" | "cast_expression"))
    {
        value = above;
    }
    let Some(above) = parent(value) else { return true };
    match above.kind() {
        "method_invocation" => above.child_by_field_name("arguments").is_none_or(|arguments| {
            !children(arguments)
                .iter()
                .any(|part| part.is_named() && !part.kind().ends_with("comment"))
        }),
        "field_access" => !parent(above).is_some_and(|holder| {
            holder.kind() == "assignment_expression" && holder.child_by_field_name("left") == Some(above)
        }),
        "array_access" | "synchronized_statement" => false,
        "switch_expression" => !super::copied(unit, of),
        _ => true,
    }
}

/// Whether the node runs in the body of a `try` with a `catch` that a `NullPointerException` reaches, or its
/// innermost `try` is one with resources or one with only a `finally`.
pub fn caught(unit: &Unit, node: Node) -> bool {
    let finally = |statement: Node| {
        let clause = children(statement)
            .into_iter()
            .find(|part| part.kind() == "finally_clause");
        let mut calls = false;
        if let Some(clause) = clause {
            crate::engine::source::walk(clause, |part| {
                calls |= matches!(part.kind(), "method_invocation" | "object_creation_expression")
            });
        }
        calls
    };
    let tested = super::ends::tested(node);
    for (index, (statement, clauses)) in tries(node).into_iter().enumerate() {
        if clauses.iter().any(|clause| catches(unit, *clause, CATCHING))
            || statement.kind() == "try_with_resources_statement"
        {
            return true;
        }
        if index == 0 && clauses.is_empty() && !tested && finally(statement) {
            return true;
        }
    }
    in_finally(node)
}

/// Whether the node runs in a `finally` block of the body.
fn in_finally(node: Node) -> bool {
    let mut inner = node;
    while let Some(above) = parent(inner) {
        match above.kind() {
            "finally_clause" => return true,
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body" => return false,
            _ => inner = above,
        }
    }
    false
}

/// Whether the node runs in the body of a `try` with a `catch` of `NullPointerException` itself.
pub fn swallowed(unit: &Unit, node: Node) -> bool {
    tries(node).iter().any(|(_, clauses)| {
        clauses
            .iter()
            .any(|clause| catches(unit, *clause, &["NullPointerException"]))
    })
}

/// The `try` statements whose body the node runs in, innermost first, with their `catch` clauses.
fn tries(node: Node) -> Vec<(Node, Vec<Node>)> {
    let mut found = Vec::new();
    let mut inner = node;
    while let Some(above) = parent(inner) {
        if matches!(above.kind(), "try_statement" | "try_with_resources_statement")
            && above.child_by_field_name("body") == Some(inner)
        {
            found.push((
                above,
                children(above)
                    .into_iter()
                    .filter(|part| part.kind() == "catch_clause")
                    .collect(),
            ));
        }
        if matches!(
            above.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body"
        ) {
            break;
        }
        inner = above;
    }
    found
}

fn catches(unit: &Unit, clause: Node, wanted: &[&str]) -> bool {
    let mut found = false;
    crate::engine::source::walk(clause, |part| {
        if part.kind() == "catch_type" {
            for name in children(part).into_iter().filter(|name| name.is_named()) {
                let text = unit.finder.context.text(name);
                found |= wanted.contains(&text.rsplit('.').next().unwrap_or_default());
            }
        }
    });
    found
}
