//! The properties of an object literal whose value is one known constant, and the union members they rule out.
use super::key_of;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;
use serde_json::{Value, json};
use std::borrow::Cow;

const ASSERTIONS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion"];
const NOTHING: u32 = type_flags::NULL | type_flags::UNDEFINED | type_flags::VOID;

struct Discriminant<'v> {
    name: Cow<'v, str>,
    value: Node<'v>,
}

/// A literal, or a name or a member such as `Kind.Member` whose type may be a constant.
fn may_be_constant(value: Node) -> bool {
    let value = unwrap(value, ASSERTIONS);
    match value.kind() {
        "Literal" | "Identifier" => true,
        "TemplateLiteral" => value.nodes("expressions").is_empty(),
        "MemberExpression" => !value.flag("computed"),
        _ => false,
    }
}

fn discriminants_of(literal: Node<'_>) -> Vec<Discriminant<'_>> {
    let properties = literal.nodes("properties").into_iter();
    properties
        .filter_map(|property| {
            let (_, name) = key_of(property)?;
            let value = property.node("value").filter(|value| may_be_constant(*value))?;
            Some(Discriminant { name, value })
        })
        .collect()
}

/// The type of a value that does not take its type from the place it is written in, as a function or an object does.
pub fn own_type(types: &mut Types, property: Node) -> Option<Type> {
    let value = property.node("value")?;
    let has_own = matches!(value.kind(), "Identifier" | "MemberExpression" | "CallExpression" | "NewExpression");
    if has_own { types.type_at(value.start(), value.end()) } else { None }
}

/// Whether the member's property can have a value of the given type.
pub fn takes(types: &mut Types, member: &Type, name: &str, given: &Type) -> bool {
    let Some(declared) = declared_type(types, member, name) else { return true };
    types.is_assignable(given, &declared)
}

fn declared_type(types: &mut Types, member: &Type, name: &str) -> Option<Type> {
    let property = types.property(member, name)?;
    types.about("getTypeOfSymbol", property.id, json!({ "symbol": property.id }))
}

/// The constant a type stands for: a string, number or boolean literal, or an enum member.
fn constant(kind: &Type) -> Option<Value> {
    if kind.flags & type_flags::BOOLEAN_LITERAL != 0 {
        return kind.value.clone().or_else(|| kind.intrinsic_name.as_deref().map(|name| Value::Bool(name == "true")));
    }
    kind.value.clone().filter(|_| kind.flags & type_flags::STRING_OR_NUMBER_LITERAL != 0)
}

/// Every constant a value of the type can be; `None` when it can be anything else.
fn constants(types: &mut Types, kind: &Type) -> Option<Vec<Value>> {
    types.parts(kind).iter().map(constant).collect()
}

fn accepts(types: &mut Types, declared: &Type, given: &[Value]) -> bool {
    types.parts(declared).iter().any(|part| match constant(part) {
        Some(value) => given.contains(&value),
        None => part.flags & NOTHING == 0,
    })
}

/// The names and values that say which member of the union the literal is. As in the compiler, a spread does not
/// change them.
pub fn givens(types: &mut Types, literal: Node) -> Vec<(String, Vec<Value>)> {
    let mut givens = Vec::new();
    for discriminant in discriminants_of(literal) {
        let kind = types.type_at(discriminant.value.start(), discriminant.value.end());
        let Some(values) = kind.and_then(|kind| constants(types, &kind)) else { continue };
        givens.push((discriminant.name.into_owned(), values));
    }
    givens
}

/// Whether nothing the literal says rules this member out. A property the member lacks says nothing.
pub fn can_be(types: &mut Types, member: &Type, givens: &[(String, Vec<Value>)]) -> bool {
    givens.iter().all(|(name, values)| {
        declared_type(types, member, name).is_none_or(|declared| accepts(types, &declared, values))
    })
}
