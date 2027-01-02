//! The whole number SpotBugs knows an expression to hold on the operand stack, measured on test code: a constant (a
//! `boolean` counts as 0 or 1), a local that holds one, a field of the file whose stores all give the same one and that
//! is neither `public` nor `volatile`, the length of a known string, and arithmetic on these. A local that a loop around
//! the expression stores into is not known, nor a field left at its default value.
use super::super::dumb::numbers::values::{local, local_value, operator, primitive, whole};
use super::super::dumb::ranges::known::units;
use super::super::fields::field_key;
use super::looped::jumps::is_loop;
use super::{Method, side};
use crate::engine::source::parent;
use crate::java::helpers::arguments;
use crate::java::types::completion::literal_truth;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

const DEPTH: usize = 6;

pub fn value<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<i64> {
    value_at(method, node, 0)
}

fn within(outer: Node, inner: Node) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

/// Whether a loop around the use of a local stores into it.
fn looped(method: &Method, node: Node) -> bool {
    let name = method.context.text(node);
    let mut at = parent(node);
    while let Some(around) = at {
        if is_loop(around)
            && method
                .stores
                .iter()
                .any(|(store, stored)| *stored == name && within(around, *store))
        {
            return true;
        }
        at = parent(around);
    }
    false
}

fn value_at<'a>(method: &Method<'_, 'a>, node: Node<'a>, depth: usize) -> Option<i64> {
    let context = method.context;
    let node = unwrap(node);
    if depth > DEPTH {
        return None;
    }
    if let Some(found) = whole(context, node) {
        return Some(found);
    }
    if let Some(truth) = literal_truth(node).or_else(|| context.resolver.constant_boolean(node)) {
        return Some(i64::from(truth));
    }
    match node.kind() {
        "identifier" if local(context, node) => {
            if looped(method, node) {
                return None;
            }
            method
                .known
                .number(node)
                .map(i64::from)
                .or_else(|| value_at(method, local_value(context, node)?, depth + 1))
        }
        "identifier" | "field_access" if field_key(context, node).is_some() => {
            let mut held = method
                .known
                .stored(node)?
                .into_iter()
                .map(|stored| whole(context, stored));
            let first = held.next()??;
            held.all(|other| other == Some(first)).then_some(first)
        }
        "binary_expression" => {
            let (left, right) = (side(node, "left")?, side(node, "right")?);
            let (left, right) = (value_at(method, left, depth + 1)?, value_at(method, right, depth + 1)?);
            let found = computed(operator(context, node), left, right, primitive(context, node)? == "long")?;
            Some(found)
        }
        "unary_expression" => {
            let held = value_at(method, side(node, "operand")?, depth + 1)?;
            let found = match operator(context, node) {
                "-" => held.wrapping_neg(),
                "~" => !held,
                "+" => held,
                _ => return None,
            };
            Some(cut(found, primitive(context, node)? == "long"))
        }
        "method_invocation" if arguments(node).is_empty() => {
            let name = node.child_by_field_name("name")?;
            let object = node
                .child_by_field_name("object")
                .filter(|_| context.text(name) == "length")?;
            let text = method.known.text(object)?;
            matches!(context.resolver.type_of(node), Some(Type::Primitive("int"))).then(|| i64::from(units(&text)))
        }
        _ => method.known.number(node).map(i64::from),
    }
}

fn cut(value: i64, long: bool) -> i64 {
    if long { value } else { i64::from(value as i32) }
}

fn computed(operator: &str, left: i64, right: i64, long: bool) -> Option<i64> {
    let shift = right as u32 & if long { 63 } else { 31 };
    let found = match operator {
        "+" => left.wrapping_add(right),
        "-" => left.wrapping_sub(right),
        "*" => left.wrapping_mul(right),
        "/" if right != 0 => left.wrapping_div(right),
        "%" if right != 0 => left.wrapping_rem(right),
        "&" => left & right,
        "|" => left | right,
        "^" => left ^ right,
        "<<" => left.wrapping_shl(shift),
        ">>" => left.wrapping_shr(shift),
        ">>>" if long => (left as u64).wrapping_shr(shift) as i64,
        ">>>" => i64::from((left as u32).wrapping_shr(shift)),
        _ => return None,
    };
    Some(cut(found, long))
}
