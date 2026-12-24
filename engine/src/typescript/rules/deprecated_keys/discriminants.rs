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
const UNKNOWN_SHAPE: u32 = type_flags::ANY_OR_UNKNOWN | type_flags::INSTANTIABLE;

pub struct Discriminant<'v> {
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

pub fn discriminants_of(literal: Node<'_>) -> Vec<Discriminant<'_>> {
    let properties = literal.nodes("properties").into_iter();
    properties
        .filter_map(|property| {
            let (_, name) = key_of(property)?;
            let value = property.node("value").filter(|value| may_be_constant(*value))?;
            Some(Discriminant { name, value })
        })
        .collect()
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

/// Whether an object spread into the literal may bring the property along.
fn may_bring(types: &mut Types, spread: Node, name: &str) -> bool {
    let argument = spread.node("argument").and_then(|argument| types.type_at(argument.start(), argument.end()));
    let Some(argument) = argument else { return true };
    types.parts(&argument).iter().any(|part| part.flags & UNKNOWN_SHAPE != 0 || types.property(part, name).is_some())
}

/// Whether a spread after the property may replace its value.
fn is_overwritten(types: &mut Types, literal: Node, discriminant: &Discriminant) -> bool {
    let properties = literal.nodes("properties").into_iter();
    let mut later = properties.filter(|property| property.is("SpreadElement") && property.start() > discriminant.value.start());
    later.any(|spread| may_bring(types, spread, &discriminant.name))
}

/// The names and values that say which member of the union the literal is.
pub fn givens(types: &mut Types, literal: Node) -> Vec<(String, Vec<Value>)> {
    let mut givens = Vec::new();
    for discriminant in discriminants_of(literal) {
        let kind = types.type_at(discriminant.value.start(), discriminant.value.end());
        let Some(values) = kind.and_then(|kind| constants(types, &kind)) else { continue };
        if !is_overwritten(types, literal, &discriminant) {
            givens.push((discriminant.name.into_owned(), values));
        }
    }
    givens
}

/// Whether nothing the literal says rules this member out. A property the member lacks says nothing.
pub fn can_be(types: &mut Types, member: &Type, givens: &[(String, Vec<Value>)]) -> bool {
    givens.iter().all(|(name, values)| {
        let Some(property) = types.property(member, name) else { return true };
        let declared: Option<Type> = types.about("getTypeOfSymbol", property.id, json!({ "symbol": property.id }));
        declared.is_none_or(|declared| accepts(types, &declared, values))
    })
}
