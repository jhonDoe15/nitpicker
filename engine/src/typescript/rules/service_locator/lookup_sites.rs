//! The places that look a service up in a container directly: a container's lookup member (`container.get`,
//! `container['get']`) or the same member taken out by destructuring.
use super::container_apis::{ContainerApi, container_api_of, is_lookup_member_name};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;

pub fn is_string_literal_like(node: &At) -> bool {
    node.is(k::STRING_LITERAL) || node.is(k::NO_SUBSTITUTION_TEMPLATE_LITERAL)
}

/// `memberNameNode`: the name of a property access, or the string literal of an element access.
pub fn member_name_node(expression: &At) -> Option<At> {
    match expression.kind() {
        k::PROPERTY_ACCESS_EXPRESSION => expression.child("name"),
        k::ELEMENT_ACCESS_EXPRESSION => expression.child("argumentExpression").filter(is_string_literal_like),
        _ => None,
    }
}

fn is_assigned_pattern(literal: &At) -> Option<At> {
    let assignment = literal.parent().filter(|parent| parent.is(k::BINARY_EXPRESSION))?;
    let target = assignment.child("left").is_some_and(|left| left.same(literal));
    let assigns = assignment
        .child("operatorToken")
        .is_some_and(|operator| operator.is(k::EQUALS_TOKEN));
    if target && assigns {
        assignment.child("right")
    } else {
        None
    }
}

/// `patternSource`: the value a destructured element is taken from, and the key it is taken by.
fn pattern_source(element: &At) -> Option<(At, Option<At>)> {
    let parent = element.parent()?;
    if element.is(k::BINDING_ELEMENT) && parent.is(k::OBJECT_BINDING_PATTERN) {
        return Some((parent, element.child("propertyName").or_else(|| element.child("name"))));
    }
    let property = element.is(k::SHORTHAND_PROPERTY_ASSIGNMENT) || element.is(k::PROPERTY_ASSIGNMENT);
    let source = is_assigned_pattern(&parent).filter(|_| property && parent.is(k::OBJECT_LITERAL_EXPRESSION))?;
    Some((source, element.child("name")))
}

fn destructured_lookup(types: &mut Types, element: &At) -> Option<ContainerApi> {
    let (pattern, key) = pattern_source(element)?;
    let key = key.filter(|key| key.is(k::IDENTIFIER) || is_string_literal_like(key))?;
    let name = key.text().filter(|name| is_lookup_member_name(name))?;
    let kind = types.type_at_handle(&pattern.handle())?;
    let symbol = types.property(&kind, &name);
    container_api_of(types, symbol.as_deref())
}

/// `directLookup`: the container lookup this node is.
pub fn direct_lookup(types: &mut Types, node: &At) -> Option<ContainerApi> {
    let Some(name) = member_name_node(node) else {
        return destructured_lookup(types, node);
    };
    name.text().filter(|text| is_lookup_member_name(text))?;
    let symbol = types.symbol_at_handle(&name.handle());
    container_api_of(types, symbol.as_deref())
}
