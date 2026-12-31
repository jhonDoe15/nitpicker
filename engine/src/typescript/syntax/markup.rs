//! Markup, as the tag, its attributes and what stands inside it.
use super::expressions::{node, unknown};
use super::{Element, Kind, Node};
use oxc_ast::ast::{
    JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXChild, JSXElement, JSXElementName, JSXExpression,
};
use oxc_span::GetSpan;

fn tag(name: &JSXElementName) -> Option<String> {
    match name {
        JSXElementName::IdentifierReference(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}

pub fn element(element: &JSXElement) -> Element {
    let opening = &element.opening_element;
    let mut attributes = Vec::new();
    for attribute in &opening.attributes {
        match attribute {
            JSXAttributeItem::Attribute(attribute) => {
                let name = match &attribute.name {
                    JSXAttributeName::Identifier(identifier) => Some(identifier.name.to_string()),
                    JSXAttributeName::NamespacedName(_) => None,
                };
                if let Some(JSXAttributeValue::ExpressionContainer(container)) = &attribute.value
                    && let Some(expression) = container.expression.as_expression()
                {
                    attributes.push((name, node(expression)));
                }
            }
            JSXAttributeItem::SpreadAttribute(spread) => attributes.push((None, node(&spread.argument))),
        }
    }
    Element {
        tag: tag(&opening.name),
        attributes,
        children: children(&element.children),
    }
}

pub fn children(list: &[JSXChild]) -> Vec<Node> {
    let each = list.iter().filter_map(|child| match child {
        JSXChild::Element(inner) => Some(Node {
            at: inner.span.start,
            kind: Kind::Element(Box::new(element(inner))),
        }),
        JSXChild::ExpressionContainer(container) => match &container.expression {
            JSXExpression::EmptyExpression(_) => None,
            other => Some(other.as_expression().map_or_else(|| unknown(other.span().start), node)),
        },
        _ => None,
    });
    each.collect()
}
