//! Which pattern a reference comparison is, from the types of its two sides as the compiled code has them: two
//! strings, a boxed number or character and a value of its type or a supertype, or two types no value can share.
use super::super::Context;
use crate::java::types::model::Type;

pub const BOXED_PATTERN: &str = "RC_REF_COMPARISON";
pub const CONSTANT_PATTERN: &str = "RC_REF_COMPARISON_BAD_PRACTICE";
pub const UNRELATED_PATTERN: &str = "EC_UNRELATED_TYPES_USING_POINTER_EQUALITY";
const OBJECT: &str = "java.lang.Object";
pub const BOXES: &[&str] = &[
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Float",
    "java.lang.Double",
];
const UNBOXED: &[&str] = &["int", "long", "short", "byte", "char", "float", "double"];
pub const ARRAY_SUPERS: &[&str] = &[OBJECT, "java.lang.Cloneable", "java.io.Serializable"];

/// The primitive type a box holds.
pub fn unboxed(boxed: &str) -> Option<&'static str> {
    BOXES.iter().position(|known| *known == boxed).map(|at| UNBOXED[at])
}

pub enum Pair {
    Strings,
    /// A boxed value compared with a value of its type or a supertype: the left side's type.
    Boxed(Type),
    /// Types no value can share: the priority.
    Unrelated(u8),
}

fn class_name(kind: Option<&Type>) -> Option<&str> {
    match kind {
        Some(Type::Class(name, _)) => Some(name),
        _ => None,
    }
}

/// The left side's type as SpotBugs names it in the message: a type variable as `Object`.
fn named(kind: Option<&Type>) -> Type {
    match kind {
        Some(Type::Class(name, _)) => Type::class(name),
        Some(Type::Array(element)) => Type::Array(element.clone()),
        _ => Type::class(OBJECT),
    }
}

pub fn classify(context: &Context, left: Option<&Type>, right: Option<&Type>) -> Option<Pair> {
    let index = context.resolver.index;
    let strings = |one: Option<&Type>, two: Option<&Type>| {
        super::kinds::is_string(one) && super::kinds::holds_string(context, two)
    };
    if strings(left, right) || strings(right, left) {
        return Some(Pair::Strings);
    }
    let boxed = |one: Option<&Type>, two: Option<&Type>| {
        let Some(name) = class_name(one).filter(|name| BOXES.contains(name)) else {
            return false;
        };
        matches!(two, Some(Type::Variable(_))) || class_name(two).is_some_and(|other| index.is_subtype(name, other))
    };
    if boxed(left, right) || boxed(right, left) {
        return Some(Pair::Boxed(named(left)));
    }
    unrelated(context, left?, right?).map(Pair::Unrelated)
}

/// The first class above both classes, as SpotBugs types values that meet; `None` for an interface or an unknown class.
pub fn common_superclass(context: &Context, one: &str, two: &str) -> Option<String> {
    let index = context.resolver.index;
    let class = |name: &str| index.get(name).is_some_and(|info| !info.is_interface);
    if !class(one) || !class(two) || one == super::values::BOOLEAN || two == super::values::BOOLEAN {
        return None;
    }
    index
        .superclasses(one)
        .into_iter()
        .find(|current| index.is_subtype_seen(two, current))
}

/// The type of `c ? a : b` when both sides are numbers and of different types: javac unboxes and promotes them.
pub fn numeric_conditional(first: Option<&Type>, second: Option<&Type>) -> Option<Type> {
    let rank = |kind: Option<&Type>| -> Option<u8> {
        let name = match kind {
            Some(Type::Primitive(name)) => *name,
            Some(Type::Class(name, _)) => BOXES
                .iter()
                .position(|boxed| boxed == name)
                .map(|at| UNBOXED[at])?,
            _ => return None,
        };
        Some(match name {
            "double" => 4,
            "float" => 3,
            "long" => 2,
            "int" | "short" | "byte" | "char" => 1,
            _ => return None,
        })
    };
    let (one, two) = (rank(first)?, rank(second)?);
    if first.map(Type::name) == second.map(Type::name) {
        return None;
    }
    Some(Type::Primitive(
        ["int", "long", "float", "double"][usize::from(one.max(two) - 1)],
    ))
}

/// Whether two types may share a value.
pub fn related(context: &Context, one: &Type, two: &Type) -> bool {
    unrelated(context, one, two).is_none()
}

/// The priority SpotBugs gives two types that share no value, `None` when they may.
fn unrelated(context: &Context, left: &Type, right: &Type) -> Option<u8> {
    match (left, right) {
        (Type::Array(one), Type::Array(two)) => arrays(context, one, two),
        (Type::Array(_), Type::Class(name, _)) | (Type::Class(name, _), Type::Array(_)) => {
            (known(context, name) && !ARRAY_SUPERS.contains(&name.as_str())).then_some(1)
        }
        (Type::Class(one, _), Type::Class(two, _)) => classes(context, one, two),
        _ => None,
    }
}

fn arrays(context: &Context, one: &Type, two: &Type) -> Option<u8> {
    match (one, two) {
        (Type::Primitive(first), Type::Primitive(second)) => (first != second).then_some(1),
        (Type::Primitive(_), _) | (_, Type::Primitive(_)) => Some(1),
        _ => unrelated(context, one, two),
    }
}

/// Whether the run knows the class and every type above it.
pub fn known(context: &Context, name: &str) -> bool {
    let index = context.resolver.index;
    index.get(name).is_some()
        && index
            .lineage_seen(name)
            .iter()
            .all(|ancestor| index.get(ancestor).is_some())
}

fn classes(context: &Context, one: &str, two: &str) -> Option<u8> {
    let index = context.resolver.index;
    if !known(context, one)
        || !known(context, two)
        || index.is_subtype_seen(one, two)
        || index.is_subtype_seen(two, one)
    {
        return None;
    }
    let (first, second) = (index.get(one)?, index.get(two)?);
    let util = |name: &str| name.starts_with("java.util.");
    let closed = |name: &str, info: &crate::java::types::model::ClassInfo| {
        use crate::java::types::model::flag::{ENUM, FINAL};
        info.flags & FINAL != 0 || info.flags & ENUM != 0 && !context.project.extended.contains(name)
    };
    match (first.is_interface, second.is_interface) {
        (false, false) => Some(1),
        (true, true) => Some(2),
        (true, false) => Some(if closed(two, second) || util(one) || util(two) {
            1
        } else {
            2
        }),
        (false, true) => Some(if closed(one, first) || util(one) || util(two) {
            1
        } else {
            2
        }),
    }
}

/// A type as the message shows it: `java.lang` classes and classes of the package `own` is in without their package.
pub fn shown(context: &Context, kind: &Type, own: &str) -> String {
    match kind {
        Type::Array(element) => format!("{}[]", shown(context, element, own)),
        Type::Class(name, _) => super::shown(&super::super::names::binary(context, name), own),
        other => other.name().clone(),
    }
}
