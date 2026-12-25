//! Handlers that do nothing a keyboard user misses: a function whose body only stops the event
//! (`stopPropagation()`, `preventDefault()`) or moves focus to an element through a ref (`inputRef.current?.focus()`).
//! Not in eslint-plugin-jsx-a11y-x: nitpicker's own exception for `click-events-have-key-events` and
//! `no-static-element-interactions`.
use super::Prop;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const EVENT_STOPS: [&str; 2] = ["stopPropagation", "preventDefault"];
const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];
const MEMO_HOOKS: [&str; 2] = ["useCallback", "useEvent"];

fn unwrapped(node: Node) -> Node {
    let mut current = node;
    while let Some(inner) = current
        .node("expression")
        .filter(|_| current.is("ChainExpression") || current.is("TSNonNullExpression"))
    {
        current = inner;
    }
    current
}

fn method_of(call: Node) -> Option<(Node, String)> {
    let callee = unwrapped(call.node("callee")?);
    let property = callee
        .node("property")
        .filter(|_| callee.is("MemberExpression") && !callee.flag("computed"))?;
    Some((unwrapped(callee.node("object")?), property.name()?.into_owned()))
}

fn is_ref_element(object: Node) -> bool {
    object.is("MemberExpression")
        && object.node("property").and_then(|property| property.name()).as_deref() == Some("current")
}

/// One statement's call: an event stop, or a focus moved through a ref.
enum Step {
    Stop,
    Focus,
}

fn step(expression: Node) -> Option<Step> {
    let call = unwrapped(expression);
    if !call.is("CallExpression") {
        return None;
    }
    match method_of(call)? {
        (_, method) if EVENT_STOPS.contains(&method.as_str()) => Some(Step::Stop),
        (object, method) if method == "focus" && is_ref_element(object) => Some(Step::Focus),
        _ => None,
    }
}

/// A body that only stops the event, with at most one focus move.
fn is_inert_body(body: Node) -> bool {
    let expressions: Vec<Option<Node>> = if body.is("BlockStatement") {
        body.nodes("body")
            .into_iter()
            .map(|statement| {
                statement
                    .node("expression")
                    .filter(|_| statement.is("ExpressionStatement"))
            })
            .collect()
    } else {
        vec![Some(body)]
    };
    if expressions.is_empty() {
        return false;
    }
    let mut focuses = 0;
    for expression in expressions {
        match expression.and_then(step) {
            Some(Step::Stop) => {}
            Some(Step::Focus) => focuses += 1,
            None => return false,
        }
    }
    focuses <= 1
}

/// The function a handler value names: inline, a local function or a const set to one (or to a memo hook's
/// callback).
fn function_of<'s>(scopes: &Scopes<'_, 's>, value: Node<'s>) -> Option<Node<'s>> {
    let value = unwrapped(value);
    if FUNCTIONS.contains(&value.kind()) {
        return Some(value);
    }
    if !value.is("Identifier") {
        return None;
    }
    let definitions = defs(scopes, value);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    match definition.kind {
        DefKind::FunctionName => Some(definition.node).filter(|node| node.is("FunctionDeclaration")),
        DefKind::Variable => {
            let declaration = definition
                .node
                .parent()
                .filter(|parent| parent.is("VariableDeclaration"))?;
            if declaration.text("kind").as_deref() != Some("const") {
                return None;
            }
            let init = unwrapped(definition.node.node("init")?);
            if FUNCTIONS.contains(&init.kind()) {
                return Some(init);
            }
            let callee = init.node("callee").filter(|_| init.is("CallExpression"))?;
            let hook = callee.name().filter(|_| callee.is("Identifier"))?;
            let first = init.list("arguments").first().copied().flatten()?;
            (MEMO_HOOKS.contains(&hook.as_ref()) && FUNCTIONS.contains(&first.kind())).then_some(first)
        }
        _ => None,
    }
}

/// Whether the prop is a handler that only stops the event or moves focus through a ref.
pub fn is_inert_handler(scopes: Option<&Scopes>, prop: Option<Prop>) -> bool {
    let (Some(scopes), Some(Prop::Attribute(_))) = (scopes, prop) else {
        return false;
    };
    let Some(expression) = prop.and_then(|prop| prop.container_expression()) else {
        return false;
    };
    function_of(scopes, expression)
        .and_then(|function| function.node("body"))
        .is_some_and(is_inert_body)
}
