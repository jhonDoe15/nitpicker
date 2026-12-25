//! What an object is by its type and by the file: plain data whose keys `Object.keys` lists, and fields that hide a
//! getter or a missing value.
use super::super::Facts;
use super::super::origins::values_of;
use super::values::all_members;
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::protocol::handles::parse_handle;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind, object_flags, symbol_flags, type_flags};

const DATA: u32 =
    symbol_flags::TYPE_LITERAL | symbol_flags::OBJECT_LITERAL | symbol_flags::INTERFACE | symbol_flags::ENUM;
/// Own properties that `Object.keys` leaves out on lists, functions and errors, which an interface can describe.
const UNLISTED: [&str; 2] = ["length", "stack"];
/// Its names ignore case on Windows, where `Object.hasOwn` finds a key that `Object.keys` spells differently.
const ENVIRONMENT: &str = "ProcessEnv";

/// A getter by its flag, or by its declaration when a mapped type or an intersection dropped the flag.
fn is_getter(property: &Symbol) -> bool {
    let declared = property
        .declarations
        .iter()
        .filter_map(|declaration| parse_handle(declaration));
    property.flags & symbol_flags::ACCESSOR != 0
        || declared
            .into_iter()
            .any(|(_, node, _)| matches!(node, kind::GET_ACCESSOR | kind::SET_ACCESSOR))
}

/// A declared property without a getter.
pub fn is_field(types: &mut Types, owner: &Type, name: &str) -> bool {
    let Some(owner) = types.apparent(owner) else {
        return false;
    };
    types
        .property(&owner, name)
        .is_some_and(|property| !is_getter(&property))
}

pub fn has_getter(facts: Facts, node: Node) -> bool {
    !all_members(facts, node, |types, owner| {
        !types.properties(owner).iter().any(is_getter)
    })
}

fn is_promised(types: &mut Types, declaration: &str) -> bool {
    let Some((index, kind::PROPERTY_DECLARATION, path)) = parse_handle(declaration) else {
        return false;
    };
    types.session.table(path).is_ok_and(|table| {
        table
            .child(index, "postfixToken")
            .is_some_and(|token| table.kind(token) == kind::EXCLAMATION_TOKEN)
    })
}

/// `this.current` where the class declares `current!: Line`.
pub fn is_promised_field(facts: Facts, member: Node) -> bool {
    let (Some(object), Some(name)) = (member.node("object"), member_name(member)) else {
        return false;
    };
    let mut types = facts.types.borrow_mut();
    let owner = types
        .type_at(object.start(), object.end())
        .and_then(|owner| types.non_nullable(&owner));
    let Some(owner) = owner.and_then(|owner| types.apparent(&owner)) else {
        return false;
    };
    let property = types.property(&owner, &name);
    property.is_some_and(|property| {
        property
            .declarations
            .iter()
            .any(|declaration| is_promised(&mut types, declaration))
    })
}

/// `{}` and an interface without members accept every value, a list and a function among them. The type of an object
/// written as `{}` does not.
fn says_nothing(types: &mut Types, kind: &Type, properties: &[Symbol]) -> bool {
    let is_written = kind.object_flags & object_flags::OBJECT_LITERAL != 0;
    !is_written && properties.is_empty() && !types.has_index(kind)
}

/// A property declared beside a call signature, which a mapped type leaves out.
fn is_on_function(types: &mut Types, property: &Symbol) -> bool {
    property.declarations.iter().any(|declaration| {
        let Some((index, _, path)) = parse_handle(declaration) else {
            return true;
        };
        types.session.table(path).map_or(true, |table| {
            let is_signature =
                |member: u32| matches!(table.kind(member), kind::CALL_SIGNATURE | kind::CONSTRUCT_SIGNATURE);
            table
                .parent(index)
                .is_some_and(|owner| table.listed(owner, "members").into_iter().any(is_signature))
        })
    })
}

fn is_plain(types: &mut Types, kind: &Type) -> bool {
    if kind.flags & type_flags::INTERSECTION != 0 {
        return types.parts(kind).iter().all(|part| is_plain(types, part));
    }
    if kind.flags & type_flags::OBJECT == 0 || kind.is_tuple || types.is_array_type(kind) {
        return false;
    }
    if types.signature_count(kind, false) + types.signature_count(kind, true) > 0 {
        return false;
    }
    let properties = types.properties(kind);
    let from_library = |types: &mut Types, declarations: &[String]| {
        declarations
            .iter()
            .any(|declaration| types.file_kind(declaration).default_library)
    };
    if says_nothing(types, kind, &properties)
        || properties
            .iter()
            .any(|property| UNLISTED.contains(&property.name.as_str()))
        || properties
            .iter()
            .any(|property| from_library(types, &property.declarations))
    {
        return false;
    }
    if kind.object_flags & object_flags::MAPPED != 0 {
        return !types.type_text(kind).contains(ENVIRONMENT)
            && !properties.iter().any(|property| is_on_function(types, property));
    }
    types.symbol(kind).is_some_and(|symbol| {
        symbol.flags & DATA != 0
            && symbol.flags & symbol_flags::CLASS == 0
            && symbol.name != ENVIRONMENT
            && !from_library(types, &symbol.declarations)
    })
}

/// `Object.defineProperty(value, ...)` somewhere in the file, on the object or on another name given to it: the key it
/// adds is not listed unless it asks for that.
fn has_defined_key<'a>(facts: Facts<'a>, node: Node<'a>) -> bool {
    let named = |value: Node| variable_of(facts.scopes, value).filter(|_| value.is("Identifier"));
    let is_one = |one: Node, other: Node| match (named(one), named(other)) {
        (None, None) => facts.source(one) == facts.source(other),
        (one, other) => one == other,
    };
    let is_same = |target: Node<'a>| {
        is_one(target, node)
            || values_of(facts, target).into_iter().any(|value| is_one(value, node))
            || values_of(facts, node).into_iter().any(|value| is_one(value, target))
    };
    node.view.nodes().filter(|call| call.is("CallExpression")).any(|call| {
        let defines = call
            .node("callee")
            .and_then(|callee| callee.node("property"))
            .and_then(|property| property.name());
        matches!(defines.as_deref(), Some("defineProperty" | "defineProperties"))
            && call.nodes("arguments").first().is_some_and(|target| is_same(*target))
    })
}

/// `Object.create(null, { key: { value } })`, whose keys are not listed either.
fn is_created_with_keys(node: Node) -> bool {
    let call = unwrapped(node);
    call.is("CallExpression")
        && call.nodes("arguments").len() > 1
        && called_member(call).and_then(member_name).as_deref() == Some("create")
}

fn is_environment(node: Node) -> bool {
    node.is("MemberExpression")
        && member_name(node).as_deref() == Some("env")
        && node
            .node("object")
            .is_some_and(|object| object.name().as_deref() == Some("process"))
}

pub fn is_plain_object<'a>(facts: Facts<'a>, node: Node<'a>) -> bool {
    let object = unwrapped(node);
    all_members(facts, node, is_plain)
        && !has_defined_key(facts, node)
        && !values_of(facts, object)
            .into_iter()
            .any(|value| is_created_with_keys(value) || is_environment(value))
}
