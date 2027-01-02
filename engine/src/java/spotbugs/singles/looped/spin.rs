//! SP_SPIN_ON_FIELD (FindSpinLoop), measured on test code, priority 2: a loop that does nothing but read a field until it
//! changes. javac jumps back from the test of the field to its load when
//! - the loop has an empty body and its test is the field, `!field`, a comparison of it with `null`, 0, `false` with
//!   `==` or `!=`, or an `||` that starts with one of these;
//! - the loop runs for ever and its body is one `if` on such a test, or on an `&&` that starts with one, or starts with
//!   `if (test) continue;`.
//!
//! Not when the code after the loop only jumps back to the start of a loop around it, as javac then writes one jump for
//! both. Once per field and line: the line of the `while` or the `if`. The SARIF place is the field.
use super::super::super::dumb::numbers::values::{operator, whole};
use super::super::super::fields::field_key;
use super::super::super::{Context, names, place};
use super::super::{Method, Single, side};
use super::jumps::ends_loop;
use super::statements;
use crate::engine::source::named_children;
use crate::java::types::completion::literal_truth;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const PATTERN: &str = "SP_SPIN_ON_FIELD";

/// The field a test reads and compares with nothing.
fn field<'a>(context: &Context, test: Node<'a>) -> Option<Node<'a>> {
    let mut test = unwrap(test);
    while test.kind() == "unary_expression" && operator(context, test) == "!" {
        test = side(test, "operand")?;
    }
    if test.kind() == "binary_expression" {
        let right = side(test, "right")?;
        let nothing =
            right.kind() == "null_literal" || literal_truth(right) == Some(false) || whole(context, right) == Some(0);
        if !matches!(operator(context, test), "==" | "!=") || !nothing {
            return None;
        }
        test = side(test, "left")?;
    }
    matches!(test.kind(), "identifier" | "field_access")
        .then(|| field_key(context, test).map(|_| test))
        .flatten()
        .filter(|node| context.resolver.constant_boolean(*node).is_none())
}

/// The field first tested by a condition whose tests are joined by `joint`.
fn first<'a>(context: &Context, test: Node<'a>, joint: &str) -> Option<Node<'a>> {
    let test = unwrap(test);
    if test.kind() == "binary_expression" && operator(context, test) == joint {
        return first(context, side(test, "left")?, joint);
    }
    field(context, test)
}

fn empty(body: Node) -> bool {
    match body.kind() {
        ";" | "continue_statement" => true,
        "block" => statements(body).into_iter().all(empty),
        _ => false,
    }
}

/// The field, and the statement whose line the finding is on.
fn spun<'a>(context: &Context, looped: Node<'a>) -> Option<(Node<'a>, Node<'a>)> {
    let body = looped.child_by_field_name("body")?;
    let test = side(looped, "condition").filter(|test| literal_truth(*test) != Some(true));
    if looped.child_by_field_name("update").is_some() || !super::jumps::is_loop(looped) {
        return None;
    }
    if let Some(test) = test {
        let found = empty(body).then(|| first(context, test, "||")).flatten()?;
        let at = if looped.kind() == "while_statement" { looped } else { found };
        return Some((found, at)).filter(|_| looped.kind() == "do_statement" || !ends_loop(context, looped));
    }
    let parts = statements(body);
    let check = *parts.first().filter(|part| part.kind() == "if_statement")?;
    let condition = side(check, "condition")?;
    let goes_on = check
        .child_by_field_name("consequence")
        .is_some_and(|branch| matches!(statements(branch)[..], [only] if only.kind() == "continue_statement"));
    if goes_on {
        let out = parts.get(1).is_some_and(|part| part.kind() == "break_statement") && ends_loop(context, looped);
        return first(context, condition, "||").filter(|_| !out).map(|found| (found, check));
    }
    (parts.len() == 1 && check.child_by_field_name("alternative").is_none())
        .then(|| first(context, condition, "&&"))
        .flatten()
        .map(|found| (found, check))
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if !matches!(node.kind(), "while_statement" | "do_statement" | "for_statement") {
        return None;
    }
    let (found, at) = spun(context, node)?;
    let (class, name) = field_key(context, found)?;
    let binary = names::binary(context, &class);
    let shown = format!("{}.{name}", binary.rsplit('.').next().unwrap_or(&binary));
    Some(Single {
        pattern: PATTERN,
        line: context.line(if at == found { named_children(found).last().copied().unwrap_or(found) } else { at }),
        node,
        priority: 2,
        message: format!("Spinning on {shown} in {label}"),
        place: place::member(context, &class, &name),
        arguments: vec![shown, label.to_string()],
    })
}
