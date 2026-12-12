//! `react-x/no-array-index-key` of `eslint-plugin-react-x`: an iterator callback's index parameter in a `key`.
use super::{TYPE_EXPRESSIONS, callee_name, is_api, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

pub const RULE: &str = "react-x/no-array-index-key";
const MESSAGE: &str = "Do not use item index in the array as its key.";
const COERCIONS: [&str; 2] = ["Number", "String"];

fn index_position(method: &str) -> Option<usize> {
    match method {
        "every" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap" | "forEach" | "map" | "some" => Some(1),
        "reduce" | "reduceRight" => Some(2),
        _ => None,
    }
}

/// `isArrayIndexReference`.
fn is_index(context: &Context, scopes: &Scopes, node: Node) -> bool {
    if !node.is("Identifier") {
        return false;
    }
    let Some(definition) = defs(scopes, node).into_iter().next() else { return false };
    if definition.kind != DefKind::Parameter {
        return false;
    }
    let callback = definition.node;
    if !callback.is("ArrowFunctionExpression") && !callback.is("FunctionExpression") {
        return false;
    }
    let mut argument = callback;
    while let Some(parent) = argument.parent().filter(|parent| TYPE_EXPRESSIONS.contains(&parent.kind())) {
        argument = parent;
    }
    let Some(call) = argument.parent().filter(|parent| parent.is("CallExpression")) else { return false };
    let Some(callee) = call.node("callee").map(unwrap).filter(|callee| callee.is("MemberExpression")) else { return false };
    let Some(property) = callee.node("property").filter(|property| property.is("Identifier")) else { return false };
    let Some(position) = property.name().and_then(|name| index_position(&name)) else { return false };
    let children = is_api(context, callee, "Children.map") || is_api(context, callee, "Children.forEach");
    if call.list("arguments").get(usize::from(children)).copied().flatten() != Some(argument) {
        return false;
    }
    let Some(param) = callback.list("params").get(position).copied().flatten() else { return false };
    param == definition.name || (param.is("AssignmentPattern") && param.node("left") == Some(definition.name))
}

fn binary_identifiers<'v>(side: Node<'v>, found: &mut Vec<Node<'v>>) {
    if side.is("Identifier") {
        found.push(side);
    } else if side.is("BinaryExpression") {
        for part in [side.node("left"), side.node("right")].into_iter().flatten() {
            binary_identifiers(part, found);
        }
    }
}

/// `visitKeyExpression`: the index references the key's value is built from.
fn key_indexes<'s>(context: &Context, scopes: &Scopes<'_, 's>, node: Node<'s>, found: &mut Vec<Node<'s>>) {
    let index = |candidate: &Node| is_index(context, scopes, *candidate);
    match node.kind() {
        "Identifier" if index(&node) => found.push(node),
        "TemplateLiteral" => found.extend(node.nodes("expressions").into_iter().filter(index)),
        "BinaryExpression" => {
            let mut identifiers = Vec::new();
            binary_identifiers(node, &mut identifiers);
            found.extend(identifiers.into_iter().filter(index));
        }
        "ConditionalExpression" => {
            for branch in [node.node("consequent"), node.node("alternate")].into_iter().flatten() {
                key_indexes(context, scopes, branch, found);
            }
        }
        "LogicalExpression" => {
            for side in [node.node("left"), node.node("right")].into_iter().flatten() {
                key_indexes(context, scopes, side, found);
            }
        }
        "CallExpression" => {
            let Some(callee) = node.node("callee").map(unwrap) else { return };
            if callee.is("MemberExpression") && callee_name(node).as_deref() == Some("toString") {
                if let Some(object) = callee.node("object").filter(index) {
                    found.push(object);
                    return;
                }
            }
            let argument = node.list("arguments").first().copied().flatten();
            let coerced = callee.is("Identifier") && callee.name().is_some_and(|name| COERCIONS.contains(&name.as_ref()));
            if let Some(argument) = argument.filter(|argument| coerced && index(argument)) {
                found.push(argument);
            }
        }
        _ => {}
    }
}

/// `getPropsObject`: the props object of `createElement` or `cloneElement`.
fn props_object<'s>(context: &Context, call: Node<'s>) -> Option<Node<'s>> {
    let callee = unwrap(call.node("callee")?);
    let props = call.list("arguments").get(1).copied().flatten();
    if is_api(context, callee, "createElement") {
        return props.map(unwrap).filter(|props| props.is("ObjectExpression"));
    }
    if !is_api(context, callee, "cloneElement") {
        return None;
    }
    props.filter(|props| props.is("ObjectExpression"))
}

fn is_key_property(property: Node) -> bool {
    if !property.is("Property") || property.flag("computed") {
        return false;
    }
    let Some(key) = property.node("key").map(unwrap) else { return false };
    (key.is("Identifier") && key.name().as_deref() == Some("key"))
        || (key.is("Literal") && matches!(key.get("value"), crate::typescript::rules::support::view::Value::Text(..)) && key.text("value").as_deref() == Some("key"))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if !context.selected.contains(&RULE) {
        return;
    }
    let mut found = Vec::new();
    for node in view.nodes() {
        if node.is("CallExpression") {
            let Some(props) = props_object(context, node) else { continue };
            for property in props.nodes("properties").into_iter().filter(|property| is_key_property(*property)) {
                if let Some(value) = property.node("value") {
                    key_indexes(context, scopes, value, &mut found);
                }
            }
        } else if node.is("JSXAttribute") && node.node("name").is_some_and(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("key")) {
            let Some(value) = node.node("value").filter(|value| value.is("JSXExpressionContainer")) else { continue };
            if let Some(expression) = value.node("expression") {
                key_indexes(context, scopes, expression, &mut found);
            }
        }
    }
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
