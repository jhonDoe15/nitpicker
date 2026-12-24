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

pub struct Discriminant<'v> {
    name: Cow<'v, str>,
    value: Node<'v>,
}

/// A literal, or a name or a member such as `Kind.Member` whose type may be one constant.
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

fn accepts(types: &mut Types, declared: &Type, given: &Value) -> bool {
    types.parts(declared).iter().any(|part| match constant(part) {
        Some(value) => value == *given,
        None => part.flags & NOTHING == 0,
    })
}

/// Whether nothing the literal says rules this member out. A property the member lacks says nothing.
pub fn can_be(types: &mut Types, member: &Type, given: &[Discriminant]) -> bool {
    given.iter().all(|discriminant| {
        let Some(property) = types.property(member, &discriminant.name) else { return true };
        let declared: Option<Type> = types.about("getTypeOfSymbol", property.id, json!({ "symbol": property.id }));
        let Some(declared) = declared else { return true };
        let given = types.type_at(discriminant.value.start(), discriminant.value.end());
        given.as_ref().and_then(constant).is_none_or(|given| accepts(types, &declared, &given))
    })
}
