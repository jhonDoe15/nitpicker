//! The type proofs the `no-accumulator-concat` fixes ask before they rewrite
//! (`fixes/collections/reduce/type-proofs.mts`):
//! an array with no holes, a `concat` argument that `concat` takes as written, a property the value has.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;

const NEVER_OBJECT: u32 = type_flags::STRING_LIKE
    | type_flags::NUMBER_LIKE
    | type_flags::BOOLEAN_LIKE
    | type_flags::BIG_INT_LIKE
    | type_flags::ES_SYMBOL_LIKE
    | type_flags::NULL
    | type_flags::UNDEFINED
    | type_flags::VOID;
const MAYBE_HOLE: u32 = type_flags::UNDEFINED | type_flags::VOID | type_flags::UNKNOWN;
const NULLISH: u32 = type_flags::NULL | type_flags::UNDEFINED | type_flags::VOID;

fn may_be_hole(types: &mut Types, kind: &Type) -> bool {
    types
        .union_parts(kind)
        .iter()
        .any(|member| member.flags & MAYBE_HOLE != 0)
}

fn item_types(types: &mut Types, member: &Type) -> Option<Vec<Type>> {
    if types.is_tuple_type(member) {
        return Types::is_reference(member).then(|| types.type_arguments(member));
    }
    if !types.is_array_type(member) {
        return None;
    }
    types.number_index_type(member).map(|item| vec![item])
}

/// The type at a node; a declared name is asked without the type annotation its ESTree range takes in.
fn type_of(types: &mut Types, node: Node) -> Option<Type> {
    let annotated = node.is("Identifier") && node.node("typeAnnotation").is_some();
    let end = if annotated {
        node.node("typeAnnotation")
            .map_or(node.end(), |annotation| annotation.start())
    } else {
        node.end()
    };
    types.type_at(node.start(), end)
}

/// `hasDenseArrayType`: an array or a tuple whose items are never `undefined`, `void` or `unknown`.
pub fn has_dense_array_type(types: &RefCell<Types>, node: Node) -> bool {
    let mut types = types.borrow_mut();
    if types.holds_only_arrays(node.start(), node.end()) != Some(true) {
        return false;
    }
    let Some(members) = types.non_nullable_members(node.start(), node.end()) else {
        return false;
    };
    let mut items = Vec::new();
    for member in &members {
        let Some(found) = item_types(&mut types, member) else {
            return false;
        };
        items.extend(found);
    }
    !items.iter().any(|item| may_be_hole(&mut types, item))
}

/// `hasDenseDefiniteArrayType`: a dense array that is never `null` or `undefined`.
pub fn has_dense_definite_array_type(types: &RefCell<Types>, node: Node) -> bool {
    let nullish = {
        let mut types = types.borrow_mut();
        let Some(found) = type_of(&mut types, node) else {
            return false;
        };
        types
            .union_parts(&found)
            .iter()
            .any(|member| member.flags & NULLISH != 0)
    };
    !nullish && has_dense_array_type(types, node)
}

/// `hasSingleType`: the type at the node is not a union.
pub fn has_single_type(types: &RefCell<Types>, node: Node) -> bool {
    type_of(&mut types.borrow_mut(), node).is_some_and(|found| found.flags & type_flags::UNION == 0)
}

/// `hasProperty`: the non-nullable type at the node has the property.
pub fn has_property(types: &RefCell<Types>, node: Node, name: &str) -> bool {
    let mut types = types.borrow_mut();
    let Some(found) = type_of(&mut types, node) else {
        return false;
    };
    let Some(plain) = types.non_nullable(&found) else {
        return false;
    };
    types.property(&plain, name).is_some()
}

fn is_plain_concat_member(types: &mut Types, member: &Type, arrays: bool) -> bool {
    if member.flags & NEVER_OBJECT != 0 {
        return true;
    }
    if types.is_array_type(member) || types.is_tuple_type(member) {
        let items = item_types(types, member).unwrap_or_else(|| vec![member.clone()]);
        return arrays && !items.iter().any(|item| may_be_hole(types, item));
    }
    member.flags & type_flags::OBJECT != 0
        && types.number_index_type(member).is_none()
        && !types
            .properties(member)
            .iter()
            .any(|property| property.name.contains("isConcatSpreadable"))
}

fn is_plain_concat_value(types: &RefCell<Types>, node: Node, arrays: bool) -> bool {
    let mut types = types.borrow_mut();
    let Some(found) = type_of(&mut types, node) else {
        return false;
    };
    types
        .union_parts(&found)
        .iter()
        .all(|member| is_plain_concat_member(&mut types, member, arrays))
}

/// `isPlainConcatArgument`: `concat` spreads the value's arrays and takes everything else as one item.
pub fn is_plain_concat_argument(types: &RefCell<Types>, node: Node) -> bool {
    is_plain_concat_value(types, node, true)
}

/// `isAppendedAsOne`: `concat` takes the value as one item.
pub fn is_appended_as_one(types: &RefCell<Types>, node: Node) -> bool {
    is_plain_concat_value(types, node, false)
}

/// `isPrimitiveKey`: the value is never an object, so it can stand as a key.
pub fn is_primitive_key(types: &RefCell<Types>, node: Node) -> bool {
    let mut types = types.borrow_mut();
    let Some(found) = type_of(&mut types, node) else {
        return false;
    };
    types
        .union_parts(&found)
        .iter()
        .all(|member| member.flags & NEVER_OBJECT != 0)
}
