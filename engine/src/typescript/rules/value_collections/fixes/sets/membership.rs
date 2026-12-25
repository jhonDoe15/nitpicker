//! `membership.mts`: the membership tests on an array a `Set` answers with `has`.
use crate::typescript::rules::repeated_runs::{outer_of, unwrapped};
use crate::typescript::rules::repeated_work::reads_name;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::{
    equality_sides, method_call_on, number_value, returned_expression, single_parameter,
};

const ABSENT_COMPARISONS: &[&str] = &["=== -1", "== -1", "< 0", "<= -1"];
const PRESENT_COMPARISONS: &[&str] = &["!== -1", "!= -1", ">= 0", "> -1"];

/// A test of membership: the node it replaces, the element it tests, whether it asks for presence, and whether it
/// compares strictly (`===` finds no `NaN`, `has` does).
pub struct Membership<'v> {
    pub replaced: Node<'v>,
    pub element: Node<'v>,
    pub present: bool,
    pub strict: bool,
}

fn is_named(node: Node, name: &str) -> bool {
    node.is("Identifier") && node.name().as_deref() == Some(name)
}

/// `identityElement`: the value a `(x) => x === value` callback compares with.
fn identity_element(callback: Option<Node>) -> Option<Node> {
    let name = single_parameter(callback)?;
    let comparison = unwrapped(returned_expression(callback)?);
    if !comparison.is("BinaryExpression") || comparison.text("operator").as_deref() != Some("===") {
        return None;
    }
    let (left, right) = equality_sides(Some(comparison))?;
    let (left, right) = (unwrapped(left), unwrapped(right));
    if is_named(left, &name) && !reads_name(right, &name) {
        return Some(right);
    }
    (is_named(right, &name) && !reads_name(left, &name)).then_some(left)
}

/// `String(numberValue(...))` for the two numbers the comparisons name.
fn number_text(node: Option<Node>) -> Option<&'static str> {
    match number_value(node) {
        Some(value) if value == 0.0 => Some("0"),
        Some(value) if value == -1.0 => Some("-1"),
        _ => None,
    }
}

fn comparison_key(call: Node) -> Option<String> {
    let comparison = outer_of(call)
        .parent()
        .filter(|comparison| comparison.is("BinaryExpression") && comparison.node("left") == Some(call))?;
    let key = format!(
        "{} {}",
        comparison.text("operator")?,
        number_text(comparison.node("right"))?
    );
    (ABSENT_COMPARISONS.contains(&key.as_str()) || PRESENT_COMPARISONS.contains(&key.as_str())).then_some(key)
}

fn plain_call(call: Node) -> bool {
    let arguments = call.list("arguments");
    !call.flag("optional")
        && call
            .node("callee")
            .is_some_and(|callee| callee.is("MemberExpression") && !callee.flag("optional"))
        && arguments.len() == 1
        && !arguments[0].is_some_and(|argument| argument.is("SpreadElement"))
}

/// `membershipOf`: `name.includes(x)`, `name.some((y) => y === x)` or `name.indexOf(x)` compared with `-1` or `0`.
pub fn membership_of(reference: Node) -> Option<Membership> {
    let method = method_call_on(reference)?;
    let call = method.call?;
    let argument = call.list("arguments").first().copied().flatten()?;
    if !plain_call(call) || outer_of(reference) != reference {
        return None;
    }
    match method.name.as_deref() {
        Some("includes") => Some(Membership {
            replaced: call,
            element: argument,
            present: true,
            strict: false,
        }),
        Some("some") => identity_element(Some(argument)).map(|element| Membership {
            replaced: call,
            element,
            present: true,
            strict: true,
        }),
        Some("indexOf") => {
            let key = comparison_key(call)?;
            let comparison = outer_of(call).parent().filter(|_| outer_of(call) == call)?;
            Some(Membership {
                replaced: comparison,
                element: argument,
                present: PRESENT_COMPARISONS.contains(&key.as_str()),
                strict: true,
            })
        }
        _ => None,
    }
}
