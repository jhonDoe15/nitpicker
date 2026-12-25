//! Conditions on a value by its type: a string, never `NaN`, never `undefined`.
use super::super::Facts;
use super::super::origins::hides_missing;
use super::lists::is_dense;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;

/// The types that can hold `NaN`; the type of a number literal cannot.
const NAN: u32 = type_flags::NUMBER | type_flags::ENUM;
const UNDEFINED: u32 = type_flags::UNDEFINED | type_flags::VOID;
const OPEN: u32 = type_flags::ANY
    | type_flags::UNKNOWN
    | type_flags::TYPE_PARAMETER
    | type_flags::INDEXED_ACCESS
    | type_flags::CONDITIONAL;
const NUMBER_MEMBERS: [&str; 10] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toExponential",
    "toFixed",
    "toLocaleString",
    "toPrecision",
    "toString",
    "valueOf",
];

/// The types a value can have: the parts of a union, or the type alone; none when the compiler gives no type.
pub fn members(types: &mut Types, node: Node) -> Vec<Type> {
    let Some(kind) = types.type_at(node.start(), node.end()) else {
        return Vec::new();
    };
    if kind.flags & type_flags::UNION == 0 {
        vec![kind]
    } else {
        types.parts(&kind).to_vec()
    }
}

pub fn all_members(facts: Facts, node: Node, accepted: impl Fn(&mut Types, &Type) -> bool) -> bool {
    let mut types = facts.types.borrow_mut();
    let kinds = members(&mut types, node);
    !kinds.is_empty() && kinds.iter().all(|kind| accepted(&mut types, kind))
}

pub fn is_string(facts: Facts, node: Node) -> bool {
    all_members(facts, node, |_, kind| kind.flags & type_flags::STRING_LIKE != 0)
}

/// Whether the type leaves out some values, in every part of a branded type too.
fn excludes(types: &mut Types, kind: &Type, unwanted: u32) -> bool {
    types.parts(kind).iter().all(|part| part.flags & (unwanted | OPEN) == 0)
}

/// `{}` and other object types that a number fits, since it has all their members.
fn fits_number(types: &mut Types, kind: &Type) -> bool {
    kind.flags & type_flags::OBJECT != 0
        && types.signature_count(kind, false) + types.signature_count(kind, true) == 0
        && types
            .properties(kind)
            .iter()
            .all(|property| NUMBER_MEMBERS.contains(&property.name.as_str()))
}

pub fn is_never_nan(facts: Facts, node: Node) -> bool {
    all_members(facts, node, |types, kind| {
        excludes(types, kind, NAN) && !fits_number(types, kind)
    })
}

/// Never `undefined` by its type. What the type hides matters only for a list with holes: `includes(undefined)` finds a
/// hole, and a test that skips holes does not.
pub fn is_never_undefined<'a>(facts: Facts<'a>, node: Node<'a>, list: Option<Node<'a>>) -> bool {
    all_members(facts, node, |types, kind| excludes(types, kind, UNDEFINED))
        && (list.is_some_and(|list| is_dense(facts, list)) || !hides_missing(facts, node))
}

/// Whether the part reads a name declared inside the whole, such as the parameter of its callback.
pub fn names_from(facts: Facts, part: Node, whole: Node) -> bool {
    let outer = |name: Node| !part.contains(name) && whole.contains(name);
    std::iter::once(part)
        .chain(part.subtree())
        .filter(|node| node.is("Identifier"))
        .any(|node| {
            variable_of(facts.scopes, node).is_some_and(|symbol| {
                facts
                    .scopes
                    .defs(symbol)
                    .iter()
                    .any(|definition| outer(definition.name))
            })
        })
}
