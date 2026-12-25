//! The length cap a method puts on a text before `text.matches(..)` reads it (#4047): a comparison of
//! `text.length()` or `text.getBytes(..).length` with a constant that every path to the call passes, as the left
//! side of `&&` or `||` (not `|`, `^`, `==` or `!=`, which run the match anyway), the condition of the `if` or
//! `else` around the call, or an earlier `if` of the same block that returns or throws. Only a cap of at most
//! `SMALL` counts, and `redos.rs` applies it only to a pattern `shape.rs` proves linear: for the others no growth
//! bound is known, and an exponential pattern behind a 64-character cap still runs for seconds.
//! The text must be a parameter or local variable of the enclosing method or lambda that nothing in it assigns
//! again, so the length checked is the length matched; a field can change between the check and the match.
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::spotbugs::Context;
use crate::java::spotbugs::crypto::values::{Held, held};
use tree_sitter::Node;

const SMALL: i64 = 256;
const BOUNDARIES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "lambda_expression",
    "class_body",
];
/// Only these skip their right side: `|`, `^`, `==` and `!=` run the match whatever the length test says.
const SHORT_CIRCUITS: &[&str] = &["&&", "||"];
const EXITS: &[&str] = &["return_statement", "throw_statement"];

/// The cap on the receiver of a `matches` call, when the method checks one first.
pub fn capped(context: &Context, call: Node) -> Option<i64> {
    let receiver = call
        .child_by_field_name("object")
        .filter(|object| object.kind() == "identifier")?;
    let text = context.text(receiver);
    let since = settled(context, call, text)?;
    let mut current = call;
    while let Some(around) = parent(current).filter(|around| !BOUNDARIES.contains(&around.kind())) {
        let found = match around.kind() {
            "binary_expression" | "if_statement" if around.start_byte() < since => None,
            "binary_expression" if around.child_by_field_name("right") == Some(current) => around
                .child_by_field_name("left")
                .zip(operator(context, around).filter(|operator| SHORT_CIRCUITS.contains(operator)))
                .and_then(|(left, operator)| bound(context, left, text, operator == "&&")),
            "if_statement" if around.child_by_field_name("consequence") == Some(current) => {
                condition(context, around, text, true)
            }
            "if_statement" if around.child_by_field_name("alternative") == Some(current) => {
                condition(context, around, text, false)
            }
            "block" => guarded(context, around, current, text, since),
            _ => None,
        };
        if let Some(cap) = found.filter(|cap| *cap <= SMALL) {
            return Some(cap);
        }
        current = around;
    }
    None
}

/// Where the declaration the receiver resolves to starts, when it is a parameter or local in scope at the call, of
/// the method or lambda around it, that nothing in it assigns. A length check before it reads something else.
fn settled(context: &Context, call: Node, name: &str) -> Option<usize> {
    let scope = ancestor(call, BOUNDARIES).filter(|scope| scope.kind() != "class_body")?;
    let mut assigned = false;
    walk(scope, |node| {
        assigned |= node.kind() == "assignment_expression" && named(context, node, "left", name);
    });
    if assigned {
        None
    } else {
        in_scope(context, call, scope, name)
    }
}

/// The start of the declaration of `name` that encloses the call: a local declared earlier in a block around it, the
/// variable of an enhanced `for` whose body holds it, or a parameter of the scope. A local of a closed sibling block
/// does not.
fn in_scope(context: &Context, call: Node, scope: Node, name: &str) -> Option<usize> {
    let mut current = call;
    while let Some(around) = parent(current) {
        let declared = match around.kind() {
            "block" => named_children(around)
                .into_iter()
                .take_while(|child| *child != current)
                .filter(|child| child.kind() == "local_variable_declaration")
                .flat_map(named_children)
                .find(|part| part.kind() == "variable_declarator" && named(context, *part, "name", name)),
            "enhanced_for_statement" => {
                let holds = around.child_by_field_name("body") == Some(current) && named(context, around, "name", name);
                around.child_by_field_name("name").filter(|_| holds)
            }
            _ => None,
        };
        if let Some(declaration) = declared {
            return Some(declaration.start_byte());
        }
        if around == scope {
            return parameter(context, scope, name).then_some(scope.start_byte());
        }
        current = around;
    }
    None
}

/// Whether `name` is a parameter of a method, constructor or lambda: `(String x)`, `x -> ..` or `(x, y) -> ..`.
fn parameter(context: &Context, scope: Node, name: &str) -> bool {
    let Some(parameters) = scope.child_by_field_name("parameters") else {
        return false;
    };
    let listed = if parameters.kind() == "identifier" {
        vec![parameters]
    } else {
        named_children(parameters)
    };
    listed.into_iter().any(|found| match found.kind() {
        "identifier" => context.text(found) == name,
        _ => named(context, found, "name", name),
    })
}

fn named(context: &Context, node: Node, field: &str, name: &str) -> bool {
    node.child_by_field_name(field)
        .is_some_and(|found| context.text(found) == name)
}

fn operator<'c>(context: &'c Context, binary: Node) -> Option<&'c str> {
    binary
        .child_by_field_name("operator")
        .map(|operator| context.text(operator))
}

fn condition(context: &Context, statement: Node, text: &str, holds: bool) -> Option<i64> {
    bound(context, statement.child_by_field_name("condition")?, text, holds)
}

/// The cap an earlier statement of the block sets: `if (too long) { ...; return; }` with no `else`.
fn guarded(context: &Context, block: Node, statement: Node, text: &str, since: usize) -> Option<i64> {
    let before = named_children(block)
        .into_iter()
        .take_while(|child| *child != statement)
        .filter(|child| child.start_byte() > since);
    before
        .filter(|child| child.kind() == "if_statement" && child.child_by_field_name("alternative").is_none())
        .find_map(|guard| {
            let leaves = guard.child_by_field_name("consequence").is_some_and(exits);
            leaves.then(|| condition(context, guard, text, false)).flatten()
        })
}

fn exits(statement: Node) -> bool {
    EXITS.contains(&statement.kind())
        || statement.kind() == "block"
            && named_children(statement)
                .last()
                .is_some_and(|last| EXITS.contains(&last.kind()))
}

/// The upper bound on the text's length that `expression` evaluating to `holds` implies.
fn bound(context: &Context, expression: Node, text: &str, holds: bool) -> Option<i64> {
    match expression.kind() {
        "parenthesized_expression" => bound(context, named_children(expression).into_iter().next()?, text, holds),
        "unary_expression" if operator(context, expression) == Some("!") => {
            bound(context, expression.child_by_field_name("operand")?, text, !holds)
        }
        "binary_expression" => {
            let (left, right) = (
                expression.child_by_field_name("left")?,
                expression.child_by_field_name("right")?,
            );
            match operator(context, expression)? {
                "&&" if holds => bound(context, left, text, true).or_else(|| bound(context, right, text, true)),
                "||" if !holds => bound(context, left, text, false).or_else(|| bound(context, right, text, false)),
                compared => compare(context, (left, compared, right), text, holds),
            }
        }
        _ => None,
    }
}

/// `length op constant` or `constant op length`, read as the bound it gives when it evaluates to `holds`.
fn compare(context: &Context, (left, operator, right): (Node, &str, Node), text: &str, holds: bool) -> Option<i64> {
    let (operator, limit) = if length_of(context, left, text) {
        (operator, constant(context, right)?)
    } else if length_of(context, right, text) {
        (mirrored(operator)?, constant(context, left)?)
    } else {
        return None;
    };
    match (operator, holds) {
        ("<", true) | (">=", false) => Some(limit - 1),
        ("<=", true) | (">", false) => Some(limit),
        _ => None,
    }
}

fn mirrored(operator: &str) -> Option<&'static str> {
    Some(match operator {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        _ => return None,
    })
}

/// `text.length()` or `text.getBytes(..).length`.
fn length_of(context: &Context, node: Node, text: &str) -> bool {
    let named = |call: Node, name: &str| {
        call.kind() == "method_invocation"
            && call
                .child_by_field_name("name")
                .is_some_and(|found| context.text(found) == name)
            && call
                .child_by_field_name("object")
                .is_some_and(|object| context.text(object) == text)
    };
    match node.kind() {
        "method_invocation" => named(node, "length") && call_arguments(node) == 0,
        "field_access" => {
            let field = node
                .child_by_field_name("field")
                .is_some_and(|field| context.text(field) == "length");
            field
                && node
                    .child_by_field_name("object")
                    .is_some_and(|object| named(object, "getBytes"))
        }
        _ => false,
    }
}

fn call_arguments(call: Node) -> usize {
    call.child_by_field_name("arguments")
        .map_or(0, |arguments| named_children(arguments).len())
}

fn constant(context: &Context, node: Node) -> Option<i64> {
    match held(context, node) {
        Held::Text(text) => text.parse().ok(),
        _ => None,
    }
}
