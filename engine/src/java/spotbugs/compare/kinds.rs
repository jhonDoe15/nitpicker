//! What SpotBugs knows about where a `String` value came from, which sets how sure it is that comparing it with
//! `==` is a mistake. A string constant javac loads is a literal; the result of `intern()` and a read of a final
//! `String` field are static; the result of a `String` method other than `intern()` or of any `toString()` call is
//! dynamic; a `String` parameter is a parameter. Every other string is plain.
use super::super::Context;
use crate::java::types::expr::Call;
use crate::java::types::model::Type;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Literal,
    Static,
    Dynamic,
    Parameter,
    /// A parameter met with any other value: SpotBugs reports no comparison of it.
    Blocked,
}

/// The kind of values meeting after branches; `None` stands for a plain value, `null` leaves the other kind as it
/// is except for a parameter.
pub fn merge(first: Option<Kind>, first_null: bool, second: Option<Kind>, second_null: bool) -> Option<Kind> {
    use Kind::{Blocked, Dynamic, Literal, Parameter, Static};
    if first_null || second_null {
        let other = if first_null { second } else { first };
        return if other == Some(Parameter) { Some(Blocked) } else { other };
    }
    match (first, second) {
        (Some(Blocked), _) | (_, Some(Blocked)) => Some(Blocked),
        (Some(Parameter), Some(Parameter)) => Some(Parameter),
        (Some(Parameter), _) | (_, Some(Parameter)) => Some(Blocked),
        (Some(Static), _) | (_, Some(Static)) => Some(Static),
        (Some(Literal), Some(Literal)) => Some(Literal),
        (Some(Dynamic), Some(Dynamic)) => Some(Dynamic),
        _ => None,
    }
}

/// The kind of a call's result.
pub fn of_call(found: &Call, instance: bool) -> Option<Kind> {
    if found.method.returns.name() != super::values::STRING {
        return None;
    }
    if found.declaring == super::values::STRING {
        return Some(if found.method.name == "intern" {
            Kind::Static
        } else {
            Kind::Dynamic
        });
    }
    (instance && found.method.name == "toString" && found.method.parameters.is_empty()).then_some(Kind::Dynamic)
}

/// The kind of a field read: a final `String` field is static.
pub fn of_field(field: &crate::java::types::model::Field) -> Option<Kind> {
    let final_field = field.flags & crate::java::types::model::flag::FINAL != 0;
    (final_field && field.kind.name() == super::values::STRING).then_some(Kind::Static)
}

/// The pattern and priority of a comparison of two strings, from the kinds of its two sides: a parameter of a
/// public or protected method is surer.
pub fn priority(left: Option<Kind>, right: Option<Kind>, public: bool) -> Option<(&'static str, u8)> {
    use Kind::{Blocked, Dynamic, Literal, Parameter, Static};
    let sides = [left, right];
    if sides.contains(&Some(Blocked)) {
        return None;
    }
    if sides.contains(&Some(Dynamic)) {
        return Some((STRINGS, 1));
    }
    if sides.contains(&Some(Parameter)) {
        return Some((PARAMETER, if public { 1 } else { 2 }));
    }
    let fixed = sides
        .iter()
        .filter(|side| matches!(side, Some(Literal | Static)))
        .count();
    match fixed {
        2 if sides == [Some(Literal), Some(Literal)] => None,
        1 => Some((STRINGS, 3)),
        _ => Some((STRINGS, 2)),
    }
}

pub const STRINGS: &str = "ES_COMPARING_STRINGS_WITH_EQ";
pub const PARAMETER: &str = "ES_COMPARING_PARAMETER_STRING_WITH_EQ";

/// Whether a value of this type may be a `String`: `String` itself or one of its supertypes, a type variable too.
pub fn holds_string(context: &Context, kind: Option<&Type>) -> bool {
    match kind {
        Some(Type::Variable(_)) => true,
        Some(Type::Class(name, _)) => context.resolver.index.is_subtype(super::values::STRING, name),
        _ => false,
    }
}

pub fn is_string(kind: Option<&Type>) -> bool {
    matches!(kind, Some(Type::Class(name, _)) if name == super::values::STRING)
}
