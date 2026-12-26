//! `@eslint-react/jsx` and `@eslint-react/var`: attributes found by name, spread props followed through the
//! variables they name, the static values attributes hold and the DOM element an element renders.
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const POLYMORPHIC_PROP: &str = "as";

/// `getAttributeName`: the plain name, or `namespace:name`.
fn attribute_name(attribute: Node) -> Option<String> {
    let name = attribute.node("name")?;
    if name.is("JSXIdentifier") {
        return name.name().map(Cow::into_owned);
    }
    let namespace = name.node("namespace")?.name()?;
    Some(format!("{namespace}:{}", name.node("name")?.name()?))
}

/// `resolve` of `@eslint-react/var`: the node the variable's first definition gives the name.
pub fn resolve<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let definition = defs(scopes, identifier).into_iter().next()?;
    match definition.kind {
        DefKind::FunctionName | DefKind::ClassName => Some(definition.node),
        DefKind::Variable => {
            if definition.node.node("id") != Some(definition.name) {
                return None;
            }
            definition.node.node("init")
        }
        DefKind::Other if definition.node.is("TSEnumDeclaration") => Some(definition.node),
        DefKind::Other if definition.node.is("TSEnumMember") => definition.node.node("initializer"),
        _ => None,
    }
}

/// `findSpreadProperty`: the property a spread argument gives the name, later properties first.
pub fn spread_property<'s>(
    scopes: &Scopes<'_, 's>,
    argument: Node<'s>,
    name: &str,
    seen: &mut Vec<Node<'s>>,
) -> Option<Node<'s>> {
    let object = if argument.is("Identifier") {
        let mut init = resolve(scopes, argument);
        while let Some(node) = init.filter(|node| node.is("Identifier") && !seen.contains(node)) {
            seen.push(node);
            init = resolve(scopes, node);
        }
        init.filter(|node| node.is("ObjectExpression"))
    } else {
        Some(argument).filter(|node| node.is("ObjectExpression"))
    }?;
    if seen.contains(&object) {
        return None;
    }
    seen.push(object);
    for property in object.list("properties").into_iter().rev().flatten() {
        if property.is("Property") {
            let key = property.node("key")?;
            if property.flag("computed") {
                if static_value(scopes, key) == Some(Js::Str(name.to_string())) {
                    return Some(property);
                }
                continue;
            }
            let named = key.is("Identifier") && key.name().as_deref() == Some(name);
            let literal = key.is("Literal")
                && matches!(key.get("value"), Value::Text(..))
                && key.text("value").as_deref() == Some(name);
            if named || literal {
                return Some(property);
            }
            continue;
        }
        if let Some(found) = property
            .node("argument")
            .and_then(|inner| spread_property(scopes, inner, name, seen))
        {
            return Some(found);
        }
    }
    None
}

/// `findAttribute`: the last attribute of that name, or the last spread that gives it.
pub fn find_attribute<'s>(scopes: &Scopes<'_, 's>, element: Node<'s>, name: &str) -> Option<Node<'s>> {
    let opening = element.node("openingElement")?;
    opening.nodes("attributes").into_iter().rev().find(|attribute| {
        if attribute.is("JSXAttribute") {
            return attribute_name(*attribute).as_deref() == Some(name);
        }
        attribute
            .node("argument")
            .is_some_and(|argument| spread_property(scopes, argument, name, &mut Vec::new()).is_some())
    })
}

/// `getAttributeStaticValue`: what the attribute of that name holds, `None` when absent or not known.
pub fn static_attribute(scopes: &Scopes, element: Node, name: &str) -> Option<Js> {
    let attribute = find_attribute(scopes, element, name)?;
    if attribute.is("JSXSpreadAttribute") {
        let property = spread_property(scopes, attribute.node("argument")?, name, &mut Vec::new())?;
        return static_value(scopes, property.node("value")?);
    }
    let Some(value) = attribute.node("value") else {
        return Some(Js::Bool(true));
    };
    match value.kind() {
        "Literal" => literal_value(value),
        "JSXExpressionContainer" => value
            .node("expression")
            .filter(|expression| !expression.is("JSXEmptyExpression"))
            .and_then(|expression| static_value(scopes, expression)),
        _ => None,
    }
}

fn literal_value(literal: Node) -> Option<Js> {
    match literal.get("value") {
        Value::Text(..) => literal.text("value").map(|text| Js::Str(text.into_owned())),
        Value::Bool(value) => Some(Js::Bool(value)),
        Value::Number(value) => Some(Js::Num(value)),
        Value::Null if literal.is_null_value() => Some(Js::Null),
        _ => None,
    }
}

/// `getElementFullType`: `div`, `Foo.Bar`, `svg:path`.
pub fn element_full_type(element: Node) -> Option<String> {
    fn qualified(name: Node) -> Option<String> {
        match name.kind() {
            "JSXIdentifier" => name.name().map(Cow::into_owned),
            "JSXNamespacedName" => Some(format!(
                "{}:{}",
                name.node("namespace")?.name()?,
                name.node("name")?.name()?
            )),
            _ => Some(format!(
                "{}.{}",
                qualified(name.node("object")?)?,
                qualified(name.node("property")?)?
            )),
        }
    }
    qualified(element.node("openingElement")?.node("name")?)
}

/// `charAt(0) === charAt(0).toLowerCase()` on a UTF-16 string.
fn starts_lowercase(name: &str) -> bool {
    let Some(first) = name.chars().next() else { return true };
    if first.len_utf16() > 1 {
        return true;
    }
    let lower: String = first.to_lowercase().collect();
    lower == first.to_string()
}

/// `createJsxElementResolver(...).resolve(node).domElementType`: the element's name, or the string its `as` prop
/// names, lowercased, on a component.
pub fn dom_element_type(scopes: &Scopes, element: Node) -> Option<String> {
    let name = element_full_type(element)?;
    let head = element.node("openingElement")?.node("name")?;
    if head.is("JSXIdentifier") && head.name().is_some_and(|name| starts_lowercase(&name)) {
        return Some(name);
    }
    match static_attribute(scopes, element, POLYMORPHIC_PROP) {
        Some(Js::Str(polymorphic)) => Some(polymorphic.to_lowercase()),
        _ => Some(name),
    }
}
