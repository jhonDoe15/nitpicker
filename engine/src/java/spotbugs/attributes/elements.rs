//! PA_PUBLIC_ARRAY_ATTRIBUTE, measured on test code: a public field of a top-level class, interface or record (not
//! an enum or annotation) whose array a method of that class stores an element into with `aastore`: the element type
//! is a reference (`String[]`, `Object[]`, `int[][]` given a row) and the array is the field's value, also through a
//! cast or a local that one store gives the field. The declared type does not count, an `Object` field cast to
//! `String[]` reports too. A lambda counts; a constructor, the static initializer, a method named `init` or
//! `initialize`, and nested, local or anonymous classes do not, nor does another class. `System.arraycopy`,
//! `Arrays.fill`, a copy from `clone()`, a getter's result, a ternary between two fields and a row of a
//! two-dimensional array (`grid[0][1] = v`) are quiet. A field reports once: when a method stores the field itself
//! before any element (PA_PUBLIC_PRIMITIVE_ATTRIBUTE), the element stores are quiet, and the other way round.
//! Priority 2; the finding sits where PA_PUBLIC_PRIMITIVE_ATTRIBUTE's would.
use super::super::Context;
use super::super::dumb::numbers::values::local_value;
use super::super::fields::field_key;
use super::{Write, sets_inside};
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use tree_sitter::Node;

pub const ARRAY: &str = "PA_PUBLIC_ARRAY_ATTRIBUTE";
const DEPTH: usize = 4;

/// The field whose array the left side of an element store `a[i] = v` writes into.
pub fn target(context: &Context, left: Node) -> Option<(String, String)> {
    let left = crate::java::types::expr::unwrap(left);
    if left.kind() != "array_access" || reference_element(context, left) == Some(false) {
        return None;
    }
    loaded(context, left.child_by_field_name("array")?, 0)
}

/// Whether the stored element is a reference, by the type of the access; unknown when the types do not tell.
fn reference_element(context: &Context, access: Node) -> Option<bool> {
    match context.resolver.type_of(access)? {
        Type::Primitive(_) => Some(false),
        _ => Some(true),
    }
}

fn loaded(context: &Context, array: Node, depth: usize) -> Option<(String, String)> {
    let array = crate::java::types::expr::unwrap(array);
    if depth > DEPTH {
        return None;
    }
    match array.kind() {
        "cast_expression" => loaded(context, array.child_by_field_name("value")?, depth + 1),
        "field_access" => field_key(context, array),
        "identifier" => match field_key(context, array) {
            Some(key) => Some(key),
            None => loaded(context, local_value(context, array)?, depth + 1),
        },
        _ => None,
    }
}

/// A top-level class, interface or record whose public fields count.
pub fn counted_class(info: &ClassInfo) -> bool {
    let simple = info
        .name
        .get(info.package.len()..)
        .unwrap_or_default()
        .trim_start_matches('.');
    !simple.contains('.') && info.flags & (flag::ENUM | flag::ANNOTATION) == 0
}

fn rank(write: &Write) -> (super::writes::Order, &String) {
    (write.order, &write.file)
}

/// Which of the two patterns a field takes, if any: the first store or element store a method of its class makes.
pub fn decide(
    info: &ClassInfo,
    declared: &Field,
    stores: &[Write],
    elements: &[Write],
    primitive: bool,
) -> Option<&'static str> {
    let store = stores
        .iter()
        .filter(|write| primitive && sets_inside(write))
        .min_by(|a, b| rank(a).cmp(&rank(b)));
    let public = declared.flags & flag::PUBLIC != 0;
    let element = elements
        .iter()
        .filter(|write| public && counted_class(info) && sets_inside(write))
        .min_by(|a, b| rank(a).cmp(&rank(b)));
    match (store, element) {
        (Some(store), Some(element)) if rank(element) < rank(store) => Some(ARRAY),
        (Some(_), _) => Some("PA_PUBLIC_PRIMITIVE_ATTRIBUTE"),
        (None, Some(_)) => Some(ARRAY),
        (None, None) => None,
    }
}
