//! IM_AVERAGE_COMPUTATION_COULD_OVERFLOW: an array element read at `(a + b) / 2` or `(a + b) >> 1`, directly or
//! through locals, where the sum is an `int` one and neither its last operand nor its first alone is a constant;
//! priority 2, on the line in effect at the division. Hardened, not when both were `char`, `short` or `byte`, whose
//! sum fits.
use super::super::Context;
use super::super::dumb::found::Found;
use super::super::dumb::numbers::values::{binary_operator, operands, operator, primitive, stores, whole};
use super::super::hardened;
use super::{Method, operation, side, written};
use crate::engine::source::parent;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const PATTERN: &str = "IM_AVERAGE_COMPUTATION_COULD_OVERFLOW";
const COPIES: usize = 6;

/// The expression a local holds here, through copies and casts to `int`, when one store gives it.
fn origin<'a>(context: &Context, node: Node<'a>) -> Node<'a> {
    let mut node = unwrap(node);
    for _ in 0..COPIES {
        let next = match node.kind() {
            "identifier" => match stores(context, node, context.text(node))[..] {
                [store] if store.kind() == "variable_declarator" => side(store, "value"),
                [store] if store.kind() == "assignment_expression" => match operator(context, store) {
                    "=" => side(store, "right"),
                    _ => Some(store),
                },
                _ => None,
            },
            "cast_expression" if primitive(context, node) == Some("int") => side(node, "value"),
            _ => None,
        };
        let Some(next) = next.filter(|next| *next != node) else {
            break;
        };
        node = next;
    }
    node
}

fn written_to(context: &Context, access: Node) -> bool {
    parent(access).is_some_and(|holder| {
        holder.kind() == "assignment_expression"
            && operator(context, holder) == "="
            && holder.child_by_field_name("left") == Some(access)
    })
}

fn fits(context: &Context, sum: (Node, Node)) -> bool {
    let small = |node| matches!(primitive(context, node), Some("char" | "short" | "byte"));
    small(sum.0) && small(sum.1)
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    if node.kind() != "array_access" || !method.halves || written_to(context, node) {
        return None;
    }
    let half = origin(context, side(node, "index")?);
    let (whole_sum, _) = operation(context, half, "/")
        .filter(|(_, by)| written(context, *by) == Some(2))
        .or_else(|| operation(context, half, ">>").filter(|(_, by)| written(context, *by) == Some(1)))?;
    let sum = origin(context, whole_sum);
    let (left, right) = operands(sum).filter(|_| binary_operator(context, sum) == "+")?;
    if primitive(context, sum) != Some("int")
        || whole(context, left).is_some()
        || whole(context, right).is_some()
        || (hardened() && fits(context, (left, right)))
    {
        return None;
    }
    let message = format!("Computation of average could overflow in {}", method.label);
    Some(method.found(PATTERN, half, 2, message))
}
