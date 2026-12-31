//! What the values of an object literal, and the properties it lacks, say about the union member it is.
use super::key_of;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{symbol_flags, type_flags};
use serde_json::{Value, json};

const ASSERTIONS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion"];

/// The types of the values that have one of their own, and every name when no other can come along.
pub struct Given {
    values: Vec<(String, Type)>,
    names: Option<Vec<String>>,
}

/// Whether a value does not take its type from the place it is written in, as a function or an object does.
fn has_own_type(value: Node) -> bool {
    matches!(
        unwrap(value, ASSERTIONS).kind(),
        "Literal" | "TemplateLiteral" | "Identifier" | "MemberExpression" | "CallExpression" | "NewExpression"
    )
}

/// The constant a type stands for: a string, number or boolean literal, or an enum member.
fn constant(kind: &Type) -> Option<Value> {
    if kind.flags & type_flags::BOOLEAN_LITERAL != 0 {
        return kind
            .value
            .clone()
            .or_else(|| kind.intrinsic_name.as_deref().map(|name| Value::Bool(name == "true")));
    }
    kind.value
        .clone()
        .filter(|_| kind.flags & type_flags::STRING_OR_NUMBER_LITERAL != 0)
}

pub fn members_of(types: &mut Types, kind: &Type) -> Vec<Type> {
    if kind.flags & type_flags::UNION == 0 {
        vec![kind.clone()]
    } else {
        types.parts(kind).to_vec()
    }
}

/// Whether some value of the given type fits the declared one. Constants are compared without asking the compiler.
fn fits(types: &mut Types, given: &Type, declared: &Type) -> bool {
    let (given, taken) = (members_of(types, given), members_of(types, declared));
    let constants: Option<Vec<Value>> = given.iter().chain(&taken).map(constant).collect();
    match constants {
        Some(constants) => {
            let (given, taken) = constants.split_at(given.len());
            given.iter().any(|value| taken.contains(value))
        }
        None => given.iter().any(|part| types.is_assignable(part, declared)),
    }
}

pub fn given_by(types: &mut Types, literal: Node) -> Given {
    let mut given = Given {
        values: Vec::new(),
        names: Some(Vec::new()),
    };
    for property in literal.nodes("properties") {
        let Some((_, name)) = key_of(property) else {
            given.names = None;
            continue;
        };
        if let Some(names) = &mut given.names {
            names.push(name.to_string());
        }
        let value = property.node("value").filter(|value| has_own_type(*value));
        if let Some(kind) = value.and_then(|value| types.type_at(value.start(), value.end())) {
            given.values.push((name.into_owned(), kind));
        }
    }
    given
}

fn takes(types: &mut Types, member: &Type, name: &str, value: &Type) -> bool {
    let Some(property) = types.property(member, name) else {
        return true;
    };
    let declared: Option<Type> = types.about("getTypeOfSymbol", property.id, || json!({ "symbol": property.id }));
    declared.is_none_or(|declared| fits(types, value, &declared))
}

/// Whether nothing the literal says rules this member out. A property the member lacks says nothing.
pub fn can_be(types: &mut Types, member: &Type, given: &Given) -> bool {
    let lacks_one = given.names.as_ref().is_some_and(|names| {
        let mut required = types
            .properties(member)
            .into_iter()
            .filter(|property| property.flags & symbol_flags::OPTIONAL == 0);
        required.any(|property| !names.contains(&property.name))
    });
    !lacks_one
        && given
            .values
            .iter()
            .all(|(name, value)| takes(types, member, name, value))
}
