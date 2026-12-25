//! jsx-ast-utils-x 0.1.0 (MIT), as eslint-plugin-jsx-a11y-x calls it: `propName`, `getProp`, `hasProp`,
//! `hasAnyProp`, `elementType`, `getPropValue` and `getLiteralPropValue`, over the ESTree view. Names compare
//! without case, and only `getProp` looks into an object literal spread into the element.
pub mod extract;
pub mod inert;
mod nonnull;
pub mod value;

use crate::typescript::rules::support::view::Node;
use extract::{extract_literal_stepped, extract_stepped, literal_value, text_of};
use value::{Got, Unsure, V};

/// What `getProp` finds: a `JSXAttribute`, or the `Property` of an object literal spread into the element, which
/// jsx-ast-utils turns into an attribute of the property's range.
#[derive(Clone, Copy)]
pub enum Prop<'v> {
    Attribute(Node<'v>),
    Spread(Node<'v>),
}

impl<'v> Prop<'v> {
    /// The node a report on the prop covers.
    pub fn node(&self) -> Node<'v> {
        match self {
            Prop::Attribute(node) | Prop::Spread(node) => *node,
        }
    }

    /// The attribute's value node: none for an attribute written without a value.
    pub fn value_node(&self) -> Option<Node<'v>> {
        match self {
            Prop::Attribute(node) => node.node("value"),
            Prop::Spread(property) => property.node("value"),
        }
    }

    /// The expression of the attribute's `JSXExpressionContainer`: a spread property's value is in one unless it
    /// is a literal.
    pub fn container_expression(&self) -> Option<Node<'v>> {
        let value = self.value_node()?;
        match self {
            Prop::Attribute(_) => value.node("expression").filter(|_| value.is("JSXExpressionContainer")),
            Prop::Spread(_) => (!value.is("Literal")).then_some(value),
        }
    }
}

/// `propName`.
pub fn prop_name(attribute: Node) -> Result<String, Unsure> {
    let name = attribute.node("name").ok_or(Unsure)?;
    if name.is("JSXNamespacedName") {
        let namespace = name.node("namespace").ok_or(Unsure)?;
        let local = name.node("name").ok_or(Unsure)?;
        return Ok(format!("{}:{}", text_of(namespace, "name")?, text_of(local, "name")?));
    }
    text_of(name, "name")
}

fn property_named(property: Node, wanted: &str) -> Result<bool, Unsure> {
    let Some(key) = property
        .node("key")
        .filter(|key| property.is("Property") && key.is("Identifier"))
    else {
        return Ok(false);
    };
    Ok(text_of(key, "name")?.to_uppercase() == wanted)
}

/// `getProp`: the first attribute of the name, or the first property of the name in the first object literal
/// spread that has one; a spread is never searched for `key`.
pub fn get_prop<'v>(attributes: &[Node<'v>], name: &str) -> Result<Option<Prop<'v>>, Unsure> {
    let wanted = name.to_uppercase();
    for attribute in attributes {
        if attribute.is("JSXSpreadAttribute") {
            let Some(object) = attribute
                .node("argument")
                .filter(|argument| argument.is("ObjectExpression"))
            else {
                continue;
            };
            if wanted == "KEY" {
                continue;
            }
            for property in object.nodes("properties") {
                if property_named(property, &wanted)? {
                    return Ok(Some(Prop::Spread(property)));
                }
            }
        } else if prop_name(*attribute)?.to_uppercase() == wanted {
            return Ok(Some(Prop::Attribute(*attribute)));
        }
    }
    Ok(None)
}

/// `hasProp` with its default options: spread attributes never count.
pub fn has_prop(attributes: &[Node], name: &str) -> Result<bool, Unsure> {
    let wanted = name.to_uppercase();
    for attribute in attributes.iter().filter(|attribute| attribute.is("JSXAttribute")) {
        if prop_name(*attribute)?.to_uppercase() == wanted {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn has_any_prop(attributes: &[Node], names: &[&str]) -> Result<bool, Unsure> {
    for name in names {
        if has_prop(attributes, name)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn member_name(node: Node) -> Result<String, Unsure> {
    let property = text_of(node.node("property").ok_or(Unsure)?, "name")?;
    let object = node.node("object").ok_or(Unsure)?;
    let object = if object.is("JSXMemberExpression") {
        member_name(object)?
    } else {
        text_of(object, "name")?
    };
    Ok(format!("{object}.{property}"))
}

/// `elementType` of an opening element.
pub fn element_type(opening: Node) -> Result<String, Unsure> {
    if opening.is("JSXOpeningFragment") {
        return Ok("<>".into());
    }
    let name = opening.node("name").ok_or(Unsure)?;
    match name.kind() {
        "JSXMemberExpression" => member_name(name),
        "JSXNamespacedName" => {
            let namespace = text_of(name.node("namespace").ok_or(Unsure)?, "name")?;
            Ok(format!(
                "{namespace}:{}",
                text_of(name.node("name").ok_or(Unsure)?, "name")?
            ))
        }
        _ => text_of(name, "name"),
    }
}

/// `getPropValue`: `undefined` when there is no prop, `true` for an attribute written without a value.
pub fn prop_value(prop: Option<Prop>) -> Got {
    match prop {
        None => Ok(V::Undefined),
        Some(Prop::Attribute(attribute)) => attribute.node("value").map_or(Ok(V::Bool(true)), extract::value),
        Some(Prop::Spread(property)) => spread_value(property, false),
    }
}

/// `getLiteralPropValue`.
pub fn literal_prop_value(prop: Option<Prop>) -> Got {
    match prop {
        None => Ok(V::Undefined),
        Some(Prop::Attribute(attribute)) => attribute.node("value").map_or(Ok(V::Bool(true)), literal_value),
        Some(Prop::Spread(property)) => spread_value(property, true),
    }
}

/// The value of a property turned attribute: a literal as the attribute's value, anything else in a container.
fn spread_value(property: Node, literal: bool) -> Got {
    let value = property.node("value").ok_or(Unsure)?;
    match (value.is("Literal"), literal) {
        (true, false) => extract::value(value),
        (true, true) => literal_value(value),
        (false, false) => extract_stepped(value, 0),
        (false, true) => extract_literal_stepped(value),
    }
}
