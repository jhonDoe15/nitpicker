//! `option-types.mts`: what the options object of a find says, and what the library's types take in it.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::support::fixes::edits::{is_plain_object, key_name};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::{Types, is_string_literal};
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind as k, type_flags};

const TAKES_ANY_TEXT: u32 = type_flags::ANY | type_flags::UNKNOWN | type_flags::STRING;

/// `valueOf`: the value of a property of an object literal.
pub fn value_of<'v>(options: Node<'v>, name: &str) -> Option<Node<'v>> {
    let mut properties = options.nodes("properties").into_iter();
    properties
        .find(|property| key_name(*property).as_deref() == Some(name))
        .and_then(|property| property.node("value"))
}

/// `optionAccepts`: the type the call expects of its options has the key, and takes the text for it.
pub fn option_accepts(types: &mut Types, options: Node, key: &str, text: &str) -> bool {
    let Some(property) = types
        .contextual_type(k::OBJECT_LITERAL_EXPRESSION, options.start(), options.end())
        .and_then(|expected| types.non_nullable(&expected))
        .and_then(|expected| types.property(&expected, key))
    else {
        return false;
    };
    let Some(accepted) = types.symbol_type_at(&property, options.start(), options.end()) else {
        return false;
    };
    types.union_parts(&accepted).iter().any(|part| {
        let same_text = is_string_literal(part)
            && part.flags & type_flags::ENUM_LITERAL == 0
            && part.value.as_ref().and_then(|value| value.as_str()) == Some(text);
        same_text || part.flags & TAKES_ANY_TEXT != 0
    })
}

pub fn has_only_keys(options: Node, allowed: &[&str]) -> bool {
    is_plain_object(Some(options))
        && options
            .nodes("properties")
            .into_iter()
            .all(|property| key_name(property).is_some_and(|key| allowed.contains(&key.as_str())))
}

/// `avoidsRelations`: a filter or an order, an object literal or a list of them, names no relation and no `$` path.
pub fn avoids_relations(node: Option<Node>, relations: &[&str]) -> bool {
    let Some(node) = node else { return true };
    let entries = if node.is("ArrayExpression") {
        node.nodes("elements")
    } else {
        vec![node]
    };
    entries.into_iter().all(|entry| {
        is_plain_object(Some(entry))
            && entry
                .nodes("properties")
                .into_iter()
                .filter_map(key_name)
                .all(|key| !(relations.contains(&key.as_str()) || key.starts_with('$')))
    })
}

fn is_eager_option(argument: &At) -> bool {
    argument.is(k::OBJECT_LITERAL_EXPRESSION)
        && argument.listed("properties").iter().any(|property| {
            property.is(k::PROPERTY_ASSIGNMENT)
                && property
                    .child("name")
                    .is_some_and(|name| name.table.node_text(name.index) == "eager")
                && !property
                    .child("initializer")
                    .is_some_and(|value| value.is(k::FALSE_KEYWORD))
        })
}

fn has_eager_decorator(member: &At) -> bool {
    let decorators = member.listed("modifiers").into_iter();
    decorators
        .filter(|modifier| modifier.is(k::DECORATOR))
        .filter_map(|decorator| decorator.child("expression"))
        .any(|call| call.is(k::CALL_EXPRESSION) && call.listed("arguments").iter().any(is_eager_option))
}

/// `isEagerType`: a class with a relation that every find loads.
pub fn is_eager_type(types: &mut Types, entity: &Type) -> bool {
    let Some(symbol) = types.symbol(entity) else {
        return false;
    };
    symbol.declarations.iter().any(|declaration| {
        At::of(types, declaration).is_some_and(|class| {
            (class.is(k::CLASS_DECLARATION) || class.is(k::CLASS_EXPRESSION))
                && class.listed("members").iter().any(has_eager_decorator)
        })
    })
}
