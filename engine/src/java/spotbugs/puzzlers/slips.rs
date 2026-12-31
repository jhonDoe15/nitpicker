//! Two slips, on the line in effect at the instruction:
//! - DLS_OVERWRITTEN_INCREMENT: `i = i++` or `i = i--` of a local, which leaves it as it was; priority 1.
//! - DMI_BAD_MONTH: a constant month outside 0 to 11 given to `Date.setMonth` (priority 1), to `Calendar.set` with
//!   three or more numbers or to a `GregorianCalendar` (priority 2).
use super::super::Context;
use super::super::dumb::found::Found;
use super::super::dumb::numbers::source::called_place;
use super::super::dumb::numbers::values::{local, operator, primitive, whole};
use super::super::idioms::called;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line;
use super::{Method, side};
use crate::engine::source::{children, parent};
use crate::java::helpers::arguments;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const INCREMENT: &str = "DLS_OVERWRITTEN_INCREMENT";
pub const MONTH: &str = "DMI_BAD_MONTH";
const MONTHS: std::ops::RangeInclusive<i64> = 0..=11;

/// Where an assignment stands whose value is not used again.
const STATEMENTS: &[&str] = &[
    "expression_statement",
    "for_statement",
    "lambda_expression",
    "switch_rule",
];

fn boxed(context: &Context, node: Node) -> bool {
    !matches!(context.resolver.type_of(node), Some(Type::Primitive(_)))
}

fn increment<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    if node.kind() != "assignment_expression" || operator(context, node) != "=" {
        return None;
    }
    let (left, right) = (side(node, "left")?, side(node, "right")?);
    let changed = children(right).into_iter().next()?;
    let lost = right.kind() == "update_expression"
        && local(context, left)
        && primitive(context, left) == Some("int")
        && !boxed(context, left)
        && parent(node).is_none_or(|holder| STATEMENTS.contains(&holder.kind()))
        && changed.kind() == "identifier"
        && context.text(changed) == context.text(left);
    lost.then(|| {
        let message = format!("Overwritten increment in {}", method.label);
        method.found(INCREMENT, node, 1, message)
    })
}

fn month<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let given = arguments(node);
    let named = |name: Node| matches!(context.text(name), "set" | "setMonth");
    let extended = children(node).iter().any(|part| part.kind() == "class_body");
    if given.is_empty() || extended || !node.child_by_field_name("name").is_none_or(named) {
        return None;
    }
    let call = match node.kind() {
        "object_creation_expression" => context.resolver.resolve_constructor(node)?,
        "method_invocation" => context.resolver.resolve_call(node)?,
        _ => return None,
    };
    let name = if node.kind() == "method_invocation" {
        call.method.name.as_str()
    } else {
        "<init>"
    };
    let owner = if name == "<init>" {
        call.declaring.clone()
    } else {
        written_owner(context, method.own, node)?
    };
    let (at, priority) = match (call.declaring.as_str(), name, given.len()) {
        ("java.util.Date", "setMonth", 1) if owner == call.declaring => (0, 1),
        ("java.util.Calendar", "set", 3..) if owner == call.declaring => (1, 2),
        ("java.util.GregorianCalendar", "<init>", 3..) => (1, 2),
        _ => return None,
    };
    let value = whole(context, given[at]).filter(|value| !MONTHS.contains(value))?;
    let shown = called(context, &owner, name, &call.method.parameters);
    let message = format!("Bad month value of {value} passed to {shown} in {}", method.label);
    let mut found = method.found(MONTH, node, priority, message);
    found.line = line(context, node);
    found.place = Some(called_place(context, node, &shown));
    found.arguments = vec![value.to_string(), shown, method.label.to_string()];
    Some(found)
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    increment(method, node).or_else(|| month(method, node))
}
