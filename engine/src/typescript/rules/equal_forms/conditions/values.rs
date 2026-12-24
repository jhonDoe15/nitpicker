//! Conditions on a value by its type: a string, a plain object, never `NaN`, never `undefined`.
use super::super::Facts;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{object_flags, symbol_flags, type_flags};

/// The types that can hold `NaN`; the type of a number literal cannot.
pub const NAN: u32 = type_flags::NUMBER | type_flags::ENUM;
pub const UNDEFINED: u32 = type_flags::UNDEFINED | type_flags::VOID;
const OPEN: u32 = type_flags::ANY
    | type_flags::UNKNOWN
    | type_flags::TYPE_PARAMETER
    | type_flags::INDEXED_ACCESS
    | type_flags::CONDITIONAL;
const DATA: u32 =
    symbol_flags::TYPE_LITERAL | symbol_flags::OBJECT_LITERAL | symbol_flags::INTERFACE | symbol_flags::ENUM;
/// Own properties that `Object.keys` leaves out on lists, functions and errors, which an interface can describe.
const UNLISTED: [&str; 2] = ["length", "stack"];

/// The types a value can have: the parts of a union, or the type alone; none when the compiler gives no type.
pub fn members(types: &mut Types, node: Node) -> Vec<Type> {
    let Some(kind) = types.type_at(node.start(), node.end()) else { return Vec::new() };
    if kind.flags & type_flags::UNION == 0 { vec![kind] } else { types.parts(&kind).to_vec() }
}

fn all_members(facts: Facts, node: Node, accepted: impl Fn(&mut Types, &Type) -> bool) -> bool {
    let mut types = facts.types.borrow_mut();
    let kinds = members(&mut types, node);
    !kinds.is_empty() && kinds.iter().all(|kind| accepted(&mut types, kind))
}

pub fn is_string(facts: Facts, node: Node) -> bool {
    all_members(facts, node, |_, kind| kind.flags & type_flags::STRING_LIKE != 0)
}

pub fn is_never(facts: Facts, node: Node, unwanted: u32) -> bool {
    all_members(facts, node, |_, kind| kind.flags & (unwanted | OPEN) == 0)
}

fn is_plain(types: &mut Types, kind: &Type) -> bool {
    if kind.flags & type_flags::INTERSECTION != 0 {
        return types.parts(kind).iter().all(|part| is_plain(types, part));
    }
    if kind.flags & type_flags::OBJECT == 0 || kind.is_tuple || types.is_array_type(kind) {
        return false;
    }
    if types.signature_count(kind, false) + types.signature_count(kind, true) > 0
        || UNLISTED.iter().any(|name| types.property(kind, name).is_some())
    {
        return false;
    }
    if kind.object_flags & object_flags::MAPPED != 0 {
        return true;
    }
    types.symbol(kind).is_some_and(|symbol| {
        symbol.flags & DATA != 0
            && symbol.flags & symbol_flags::CLASS == 0
            && symbol.declarations.iter().all(|declaration| !types.file_kind(declaration).default_library)
    })
}

/// `Object.defineProperty(value, ...)` somewhere in the file: the key it adds is not listed unless it asks for that.
fn has_defined_key(facts: Facts, node: Node) -> bool {
    let named = |value: Node| variable_of(facts.scopes, value).filter(|_| value.is("Identifier"));
    let is_same = |target: Node| {
        if node.is("Identifier") { named(target) == named(node) } else { facts.source(target) == facts.source(node) }
    };
    node.view.nodes().filter(|call| call.is("CallExpression")).any(|call| {
        let defines =
            call.node("callee").and_then(|callee| callee.node("property")).and_then(|property| property.name());
        matches!(defines.as_deref(), Some("defineProperty" | "defineProperties"))
            && call.nodes("arguments").first().is_some_and(|target| is_same(*target))
    })
}

pub fn is_plain_object(facts: Facts, node: Node) -> bool {
    all_members(facts, node, is_plain) && !has_defined_key(facts, node)
}

/// Whether the part reads a name declared inside the whole, such as the parameter of its callback.
pub fn names_from(facts: Facts, part: Node, whole: Node) -> bool {
    let outer = |name: Node| !part.contains(name) && whole.contains(name);
    std::iter::once(part).chain(part.subtree()).filter(|node| node.is("Identifier")).any(|node| {
        variable_of(facts.scopes, node)
            .is_some_and(|symbol| facts.scopes.defs(symbol).iter().any(|definition| outer(definition.name)))
    })
}
