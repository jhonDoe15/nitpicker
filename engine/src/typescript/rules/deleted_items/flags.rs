//! The deleted or visibility flag an element type declares, whether the type narrows it to the live value, and where
//! a body reads or writes the flag.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind as k, type_flags as f};
use serde_json::json;

const FLAGS: [&str; 6] = ["isDeleted", "deleted", "deletedAt", "archived", "hidden", "isVisible"];
const TRUE_FLAGS: [&str; 1] = ["isVisible"];
const ABSENT_FLAGS: [&str; 1] = ["deletedAt"];
const DECLARING_PARENTS: [u32; 3] = [k::INTERFACE_DECLARATION, k::CLASS_DECLARATION, k::CLASS_EXPRESSION];
const WRAPPING_TYPES: [u32; 5] = [
    k::TYPE_REFERENCE,
    k::INTERSECTION_TYPE,
    k::UNION_TYPE,
    k::PARENTHESIZED_TYPE,
    k::TYPE_OPERATOR,
];
const ASSIGNMENTS: [u32; 4] = [
    k::EQUALS_TOKEN,
    k::BAR_BAR_EQUALS_TOKEN,
    k::QUESTION_QUESTION_EQUALS_TOKEN,
    k::AMPERSAND_AMPERSAND_EQUALS_TOKEN,
];
const EMPTY: u32 = f::NULL | f::UNDEFINED;

#[derive(Clone, Debug)]
pub struct Flag {
    pub name: &'static str,
    pub key: String,
    pub narrowed: bool,
    pub alias: Option<String>,
}

/// `isDeclaringMember`: a member of an interface or class, or of an object type a type alias names.
fn is_declaring_member(declaration: &At) -> bool {
    let Some(parent) = declaration.parent() else {
        return false;
    };
    if DECLARING_PARENTS.contains(&parent.kind()) {
        return true;
    }
    if !parent.is(k::TYPE_LITERAL) {
        return false;
    }
    let mut outer = parent.parent();
    while let Some(node) = outer.as_ref().filter(|node| WRAPPING_TYPES.contains(&node.kind())) {
        outer = node.parent();
    }
    outer.is_some_and(|node| node.is(k::TYPE_ALIAS_DECLARATION))
}

/// `declarationKey`: the file and start of the declaring member.
fn declaration_key(types: &mut Types, symbol: &Symbol) -> Option<String> {
    for declaration in &symbol.declarations {
        let Some(node) = At::of(types, declaration) else {
            continue;
        };
        if is_declaring_member(&node) {
            return Some(format!("{}#{}", node.path, node.table.start(node.index)));
        }
    }
    None
}

/// `intrinsicName` of a `true` or `false` literal type; the compiler's API server sends it as the type's value.
fn is_intrinsic(kind: &Type, expected: bool) -> bool {
    let named = kind.intrinsic_name.as_deref() == Some(if expected { "true" } else { "false" });
    kind.flags & f::BOOLEAN_LITERAL != 0 && (named || kind.value == Some(serde_json::Value::Bool(expected)))
}

fn is_narrowed_type(name: &str, kind: &Type) -> bool {
    if TRUE_FLAGS.contains(&name) {
        return is_intrinsic(kind, true);
    }
    if ABSENT_FLAGS.contains(&name) {
        return kind.flags & EMPTY != 0;
    }
    is_intrinsic(kind, false)
}

fn is_date(types: &mut Types, kind: &Type) -> bool {
    kind.symbol.is_some() && types.symbol(kind).is_some_and(|symbol| symbol.name == "Date")
}

fn is_flag_type(types: &mut Types, name: &str, kind: &Type) -> bool {
    let parts: Vec<Type> = if kind.flags & f::UNION != 0 {
        types.parts(kind).to_vec()
    } else {
        vec![kind.clone()]
    };
    if ABSENT_FLAGS.contains(&name) {
        let stamp = f::STRING_LIKE | f::NUMBER_LIKE;
        let nullable = parts.iter().any(|part| part.flags & EMPTY != 0);
        let every = parts
            .iter()
            .all(|part| part.flags & (EMPTY | stamp) != 0 || is_date(types, part));
        return every && (nullable || parts.iter().any(|part| is_date(types, part)));
    }
    parts.iter().all(|part| part.flags & (EMPTY | f::BOOLEAN_LIKE) != 0)
        && parts.iter().any(|part| part.flags & f::BOOLEAN_LIKE != 0)
}

fn type_of_symbol_at(types: &mut Types, symbol: &Symbol, location: &At) -> Option<Type> {
    let found: Result<Option<Type>, String> = types.session.ask(
        "getTypeOfSymbolAtLocation",
        json!({ "symbol": symbol.id, "location": location.handle() }),
    );
    types.answered(found)
}

/// `flagOf`: the first flag the type has as a declared boolean, or a nullable date or stamp for `deletedAt`.
pub fn flag_of(types: &mut Types, kind: &Type, location: &At) -> Option<Flag> {
    for name in FLAGS {
        let Some(symbol) = types.property(kind, name) else {
            continue;
        };
        let Some(key) = declaration_key(types, &symbol) else {
            continue;
        };
        let Some(flag_type) = type_of_symbol_at(types, &symbol, location) else {
            continue;
        };
        if is_flag_type(types, name, &flag_type) {
            let alias = types.alias_name(kind);
            return Some(Flag {
                name,
                key,
                narrowed: is_narrowed_type(name, &flag_type),
                alias,
            });
        }
    }
    None
}

fn is_assigned(identifier: &At) -> bool {
    let Some(access) = identifier
        .parent()
        .filter(|access| access.is(k::PROPERTY_ACCESS_EXPRESSION))
    else {
        return false;
    };
    let Some(assignment) = access.parent().filter(|assignment| assignment.is(k::BINARY_EXPRESSION)) else {
        return false;
    };
    let named = access.child("name").is_some_and(|name| name.same(identifier));
    let left = assignment.child("left").is_some_and(|left| left.same(&access));
    let operator = assignment
        .child("operatorToken")
        .is_some_and(|token| ASSIGNMENTS.contains(&token.kind()));
    named && left && operator
}

fn walk_identifiers(root: &At, name: &str, assigned: bool) -> bool {
    let table = &root.table;
    let mut named = table
        .breadth_first(root.index)
        .into_iter()
        .filter(|index| table.kind(*index) == k::IDENTIFIER && table.text(*index).as_deref() == Some(name));
    named.any(|index| is_assigned(&root.to(index)) == assigned)
}

/// `mentionsFlag`: the body reads the flag's name anywhere.
pub fn mentions_flag(root: &At, name: &str) -> bool {
    walk_identifiers(root, name, false)
}

/// `assignsFlag`: the body sets the flag on some object.
pub fn assigns_flag(root: &At, name: &str) -> bool {
    walk_identifiers(root, name, true)
}
