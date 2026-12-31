//! Two shift patterns, on the line in effect at the operation:
//! - ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT: an `int` shifted by `>>>` and cast to `byte` or `short` right after
//!   (also `>>>=` on a variable of those types); priority 2. Not when the bits kept start at a whole byte (`byte`)
//!   or at 0 or 16 (`short`), nor when SpotBugs knows the value is not negative. Hardened, only
//!   for a value that was a `byte` or `short` before: its sign was extended, so the cast keeps ones the shift was
//!   to clear. An `int` loses nothing the code did not ask for.
//! - BSHIFT_WRONG_ADD_PRIORITY: `a << 8 + (b & c)`, which shifts by the sum, with neither `a` nor `b` a constant and
//!   the constant less than the width of `a`; priority 1 when it is 8, else 2, and one lower without the mask.
//!   Hardened, not when the sum is in parentheses.
use super::super::dumb::found::Found;
use super::super::dumb::numbers::values::{
    local, local_value, nonnegative, operands, operator, primitive, signed_byte, whole,
};
use super::super::{Context, hardened, place};
use super::{Method, operation, side, written};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const NARROWED: &str = "ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT";
pub const ADDED: &str = "BSHIFT_WRONG_ADD_PRIORITY";

/// The shift under a cast to `byte` or `short`, past parentheses and casts that change nothing, with the type.
fn cast<'a>(context: &Context, node: Node<'a>) -> Option<(Node<'a>, String)> {
    if node.kind() == "assignment_expression" {
        let kind = primitive(context, side(node, "left")?)?;
        return (operator(context, node) == ">>>=").then(|| (node, kind.to_string()));
    }
    if node.kind() != "cast_expression" {
        return None;
    }
    let kind = context.text(node.child_by_field_name("type")?).to_string();
    let mut value = side(node, "value")?;
    while value.kind() == "cast_expression" && context.text(value.child_by_field_name("type")?) == "int" {
        value = side(value, "value")?;
    }
    operation(context, value, ">>>").map(|_| (value, kind))
}

fn narrow(context: &Context, value: Node) -> bool {
    matches!(primitive(context, value), Some("byte" | "short")) || signed_byte(context, value, 0)
}

fn narrowed<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let (shift, kind) = cast(context, node)?;
    let (value, by) = operands(shift)?;
    let whole_bits = match kind.as_str() {
        "byte" => 8,
        "short" => 16,
        _ => return None,
    };
    if whole(context, by).is_some_and(|by| by % whole_bits == 0)
        || whole(context, value).is_some()
        || !matches!(primitive(context, value), Some("int" | "short" | "byte"))
        || nonnegative(context, value, 0)
        || method.narrowed.contains(&shift.id())
        || (hardened() && !narrow(context, value))
    {
        return None;
    }
    let message = format!("Unsigned right shift cast to short/byte in {}", method.label);
    Some(method.found(NARROWED, node, 2, message))
}

/// The two sides of a shift to the left, also of a variable in place, and the bits of what it shifts.
fn shifted<'a>(context: &Context, node: Node<'a>) -> Option<(Node<'a>, Node<'a>, i64)> {
    if !matches!(operator(context, node), "<<" | "<<=") {
        return None;
    }
    let (value, by) = operands(node).map(|(value, by)| (unwrap(value), unwrap(by)))?;
    let long = primitive(context, value) == Some("long");
    Some((value, by, if long { 64 } else { 32 }))
}

fn added<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let (value, by, width) = shifted(context, node)?;
    let (first, rest) = operation(context, by, "+")?;
    let held = local_value(context, first).unwrap_or(first);
    let first = whole(context, held).filter(|first| *first < width)?;
    let grouped = node
        .child_by_field_name("right")
        .is_some_and(|right| right != unwrap(right));
    if written(context, rest).is_some()
        || primitive(context, rest) == Some("long")
        || written(context, value).is_some()
        || (hardened() && grouped)
    {
        return None;
    }
    let masked = operation(context, rest, "&").is_some();
    let priority = 1 + u8::from(first != 8) + u8::from(!masked);
    if priority > 2 {
        return None;
    }
    let message = format!("Possible bad parsing of shift operation in {}", method.label);
    let mut found = method.found(ADDED, node, priority, message);
    let named = [rest, value].into_iter().find(|side| local(context, unwrap(*side)));
    found.place = named.map(|side| place::variable(method.label, context.text(unwrap(side))));
    Some(found)
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    narrowed(method, node).or_else(|| added(method, node))
}
