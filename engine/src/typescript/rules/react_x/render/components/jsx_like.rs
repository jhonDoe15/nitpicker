//! `isJsxLike` of `@eslint-react/core`: whether an expression reads as a React element, by the hint's bits.
use super::definition::is_create_element_call;
use super::hint;
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::attributes::resolve;
use crate::typescript::rules::support::view::{Node, Value};

const JSX: [&str; 15] = [
    "JSXAttribute",
    "JSXClosingElement",
    "JSXClosingFragment",
    "JSXElement",
    "JSXEmptyExpression",
    "JSXExpressionContainer",
    "JSXFragment",
    "JSXIdentifier",
    "JSXMemberExpression",
    "JSXNamespacedName",
    "JSXOpeningElement",
    "JSXOpeningFragment",
    "JSXSpreadAttribute",
    "JSXSpreadChild",
    "JSXText",
];
const ASSERTIONS: [&str; 4] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
];

fn allowed(hint: u32, bit: u32) -> bool {
    hint & bit == 0
}

fn literal(node: Node, hint: u32) -> bool {
    if node.has("bigint") {
        return allowed(hint, hint::NO_BIGINT);
    }
    match node.get("value") {
        Value::Bool(_) => allowed(hint, hint::NO_BOOLEAN),
        Value::Text(..) => allowed(hint, hint::NO_STRING),
        Value::Number(_) => allowed(hint, hint::NO_NUMBER),
        Value::Null if node.is_null_value() => allowed(hint, hint::NO_NULL),
        _ => false,
    }
}

fn visit<'v>(context: &Context<'_, 'v>, node: Option<Node<'v>>, hint: u32, seen: &mut Vec<Node<'v>>) -> bool {
    let Some(node) = node else { return false };
    if JSX.contains(&node.kind()) {
        return true;
    }
    let each = |key: &str, seen: &mut Vec<Node<'v>>| visit(context, node.node(key), hint, seen);
    match node.kind() {
        kind if ASSERTIONS.contains(&kind) => each("expression", seen),
        "AwaitExpression" => each("argument", seen),
        "Literal" => literal(node, hint),
        "TemplateLiteral" => allowed(hint, hint::NO_STRING),
        "ArrayExpression" => {
            let elements = node.list("elements");
            if elements.is_empty() {
                return allowed(hint, hint::NO_EMPTY_ARRAY);
            }
            if allowed(hint, hint::ALL_ARRAY_ELEMENTS) {
                elements.into_iter().any(|element| visit(context, element, hint, seen))
            } else {
                elements.into_iter().all(|element| visit(context, element, hint, seen))
            }
        }
        "LogicalExpression" if allowed(hint, hint::BOTH_LOGICAL_SIDES) => each("left", seen) || each("right", seen),
        "LogicalExpression" => each("left", seen) && each("right", seen),
        "ConditionalExpression" if allowed(hint, hint::BOTH_CONDITIONAL_BRANCHES) => {
            each("consequent", seen) || each("alternate", seen)
        }
        "ConditionalExpression" => each("consequent", seen) && each("alternate", seen),
        "SequenceExpression" => visit(context, node.nodes("expressions").last().copied(), hint, seen),
        "CallExpression" => is_create_element_call(context, node),
        "Identifier" if node.name().as_deref() == Some("undefined") => allowed(hint, hint::NO_UNDEFINED),
        "Identifier" => {
            if seen.contains(&node) {
                return false;
            }
            seen.push(node);
            let Some((_, scopes)) = context.estree else {
                return false;
            };
            visit(context, resolve(scopes, node), hint, seen)
        }
        _ => false,
    }
}

/// `isJsxLike(context, node, hint)`.
pub fn is_jsx_like(context: &Context, node: Option<Node>, hint: u32) -> bool {
    visit(context, node, hint, &mut Vec::new())
}
