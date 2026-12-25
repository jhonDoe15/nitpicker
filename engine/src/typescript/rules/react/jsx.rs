//! `jsx.mts`: element names, attributes and their literal values.
use crate::typescript::rules::support::view::{Node, Value};

const FIELD_ELEMENTS: [&str; 3] = ["input", "textarea", "select"];
const BUTTON_LIKE_INPUT_TYPES: [&str; 5] = ["button", "hidden", "image", "reset", "submit"];

pub fn is_field_element(name: Option<&str>) -> bool {
    name.is_some_and(|name| FIELD_ELEMENTS.contains(&name))
}

pub fn is_button_like_input_type(literal: Option<Node>) -> bool {
    literal_text(literal).is_some_and(|text| BUTTON_LIKE_INPUT_TYPES.contains(&text.as_str()))
}

pub fn is_fixed_value_input_type(literal: Option<Node>) -> bool {
    literal_text(literal)
        .is_some_and(|text| BUTTON_LIKE_INPUT_TYPES.contains(&text.as_str()) || text == "checkbox" || text == "radio")
}

/// `elementName`: the name of an element written as a plain identifier.
pub fn element_name(opening: Node) -> Option<String> {
    opening
        .node("name")
        .filter(|name| name.is("JSXIdentifier"))
        .and_then(|name| name.name())
        .map(|name| name.into_owned())
}

/// `attributeNamed`: the first attribute of that plain name.
pub fn attribute_named<'v>(opening: Node<'v>, name: &str) -> Option<Node<'v>> {
    opening.nodes("attributes").into_iter().find(|attribute| {
        attribute.is("JSXAttribute")
            && attribute
                .node("name")
                .is_some_and(|key| key.is("JSXIdentifier") && key.name().as_deref() == Some(name))
    })
}

pub fn has_spread(opening: Node) -> bool {
    opening
        .nodes("attributes")
        .into_iter()
        .any(|attribute| attribute.is("JSXSpreadAttribute"))
}

/// The literal `literalValueOf` reads its value from: the attribute's string, or a literal in braces.
pub fn literal_of(attribute: Option<Node>) -> Option<Node> {
    let value = attribute?.node("value")?;
    if value.is("Literal") {
        return Some(value);
    }
    let expression = value
        .node("expression")
        .filter(|_| value.is("JSXExpressionContainer"))?;
    expression.is("Literal").then_some(expression)
}

/// The value of such a literal as UTF-16 units, when it is a string.
pub fn literal_units(literal: Option<Node>) -> Option<Vec<u16>> {
    let literal = literal?;
    let value = literal.get("value");
    if matches!(value, Value::Text(..)) {
        literal.view.utf16(value)
    } else {
        None
    }
}

fn literal_text(literal: Option<Node>) -> Option<String> {
    literal_units(literal).map(|units| String::from_utf16_lossy(&units))
}
