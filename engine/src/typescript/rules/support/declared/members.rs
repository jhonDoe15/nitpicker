//! `analysis/imported/member-steps.mts`: the members an expression goes through, and the values of an object literal.
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::view::{Node, Value};

#[derive(Clone, PartialEq)]
pub enum Step {
    Element,
    Member(String),
}

pub fn key_of(node: Node) -> Option<String> {
    let key = node.node("key").filter(|_| !node.flag("computed"))?;
    if !key.is("Literal") {
        return name_of(Some(key));
    }
    match key.get("value") {
        Value::Text(..) => key.text("value").map(|text| text.into_owned()),
        _ => key.text("raw").map(|text| text.into_owned()),
    }
}

pub fn member_step(node: Node) -> Option<Step> {
    if !node.flag("computed") {
        return name_of(node.node("property")).map(Step::Member);
    }
    let index = node.node("property").filter(|property| property.is("Literal"))?;
    matches!(index.get("value"), Value::Number(..)).then_some(Step::Element)
}

pub fn is_const_assertion(node: Node) -> bool {
    let stated = node.node("typeAnnotation").filter(|stated| stated.is("TSTypeReference"));
    name_of(stated.and_then(|stated| stated.node("typeName"))).as_deref() == Some("const")
}

/// `propertyValue`: the value of the only property with that name, when the object literal shows all of its keys.
pub fn property_value<'s>(node: Node<'s>, step: Option<&Step>) -> Option<Node<'s>> {
    let Some(Step::Member(name)) = step.filter(|_| node.is("ObjectExpression")) else { return None };
    let properties = node.nodes("properties");
    if !properties.iter().all(|property| property.is("Property") && !property.flag("computed")) {
        return None;
    }
    let mut named = properties.into_iter().filter(|property| key_of(*property).as_deref() == Some(name));
    let property = named.next().filter(|_| named.next().is_none())?;
    property.node("value").filter(|_| property.text("kind").as_deref() == Some("init"))
}

/// `literalOf`: the expression under `as const` and `satisfies`.
pub fn literal_of(node: Node) -> Node {
    let mut current = node;
    while current.is("TSSatisfiesExpression") || (current.is("TSAsExpression") && is_const_assertion(current)) {
        let Some(inner) = current.node("expression") else { break };
        current = inner;
    }
    current
}
