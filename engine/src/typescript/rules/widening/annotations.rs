//! `widened-annotations` of the plugin: which annotations widen a value (`unknown`, `object`, `{}`, or an open
//! dictionary) and which initializers are empty or write every key.
use crate::typescript::rules::support::view::Node;

#[derive(Clone, Copy, PartialEq)]
pub enum Widening {
    Dictionary,
    Opaque,
}

const OPEN_KEY_NAMES: [&str; 1] = ["PropertyKey"];

/// The type inside any parentheses: typescript-estree drops them, oxc keeps them as `TSParenthesizedType`.
pub fn bare(node: Node) -> Node {
    let mut current = node;
    while current.is("TSParenthesizedType") {
        let Some(inner) = current.node("typeAnnotation") else {
            break;
        };
        current = inner;
    }
    current
}

fn is_open_key(key: Option<Node>) -> bool {
    let Some(key) = key.map(bare) else { return false };
    if key.is("TSStringKeyword") || key.is("TSNumberKeyword") {
        return true;
    }
    key.is("TSTypeReference")
        && key.node("typeName").is_some_and(|name| {
            name.is("Identifier") && name.name().is_some_and(|name| OPEN_KEY_NAMES.contains(&name.as_ref()))
        })
}

fn is_open_record(annotation: Node) -> bool {
    let named = annotation
        .node("typeName")
        .is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("Record"));
    let key = annotation
        .node("typeArguments")
        .and_then(|arguments| arguments.list("params").into_iter().next().flatten());
    named && is_open_key(key)
}

fn is_index_only(literal: Node) -> bool {
    let members = literal.nodes("members");
    !members.is_empty()
        && members.iter().all(|member| {
            member.is("TSIndexSignature")
                && member.nodes("parameters").iter().all(|parameter| {
                    parameter.is("Identifier")
                        && is_open_key(
                            parameter
                                .node("typeAnnotation")
                                .and_then(|annotation| annotation.node("typeAnnotation")),
                        )
                })
        })
}

pub fn widening_kind(annotation: Node) -> Option<Widening> {
    let annotation = bare(annotation);
    if annotation.is("TSUnknownKeyword") || annotation.is("TSObjectKeyword") {
        return Some(Widening::Opaque);
    }
    if annotation.is("TSTypeLiteral") {
        if annotation.nodes("members").is_empty() {
            return Some(Widening::Opaque);
        }
        return is_index_only(annotation).then_some(Widening::Dictionary);
    }
    (annotation.is("TSTypeReference") && is_open_record(annotation)).then_some(Widening::Dictionary)
}

pub fn is_empty_collection(value: Node) -> bool {
    (value.is("ObjectExpression") && value.nodes("properties").is_empty())
        || (value.is("ArrayExpression") && value.list("elements").is_empty())
}

pub fn has_written_keys(value: Node) -> bool {
    let properties = value.nodes("properties");
    value.is("ObjectExpression")
        && !properties.is_empty()
        && properties
            .iter()
            .all(|property| property.is("Property") && !property.flag("computed"))
}
