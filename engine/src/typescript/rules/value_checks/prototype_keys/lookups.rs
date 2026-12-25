//! `key in table` on a plain object literal. Ported from `in-lookups.mts`.
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const ARRAY_CALLBACKS: [&str; 7] = ["map", "filter", "forEach", "some", "every", "find", "flatMap"];

fn has_null_prototype(table: Node) -> bool {
    table.nodes("properties").into_iter().any(|property| {
        property.is("SpreadElement")
            || (!property.flag("computed")
                && property.node("key").is_some_and(|key| {
                    key.name().as_deref() == Some("__proto__")
                        || (key.is("Literal") && key.text("value").as_deref() == Some("__proto__"))
                }))
    })
}

fn without_parens(mut node: Node) -> Node {
    while node.is("TSParenthesizedType") {
        match node.node("typeAnnotation") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn is_open_annotation(annotation: Node) -> bool {
    matches!(
        without_parens(annotation).kind(),
        "TSStringKeyword" | "TSAnyKeyword" | "TSUnknownKeyword"
    )
}

fn iterates_constant_list<'v>(scopes: &Scopes<'_, 'v>, callback: Node<'v>) -> bool {
    let Some(call) = callback.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    if call.list("arguments").first().copied().flatten() != Some(callback) {
        return false;
    }
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let method = callee.node("property").and_then(|property| property.name());
    ARRAY_CALLBACKS.contains(&method.as_deref().unwrap_or(""))
        && callee
            .node("object")
            .is_some_and(|object| resolve_constant(scopes, object).is("ArrayExpression"))
}

fn is_open_key<'v>(scopes: &Scopes<'_, 'v>, key: Node<'v>) -> bool {
    if !key.is("Identifier") {
        return key.is("MemberExpression");
    }
    let Some(symbol) = scopes.declared_named(key) else {
        return false;
    };
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    let annotation = definition
        .name
        .node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"));
    match annotation {
        Some(annotation) => is_open_annotation(annotation),
        None => definition.kind == DefKind::Parameter && !iterates_constant_list(scopes, definition.node),
    }
}

pub fn in_lookup<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
        return false;
    };
    if node.text("operator").as_deref() != Some("in") || left.is("PrivateIdentifier") {
        return false;
    }
    let table = resolve_constant(scopes, unwrap(right, ASSERTION_FORMS));
    let key = unwrap(left, ASSERTION_FORMS);
    table.is("ObjectExpression")
        && !table.nodes("properties").is_empty()
        && !has_null_prototype(table)
        && is_open_key(scopes, key)
}
