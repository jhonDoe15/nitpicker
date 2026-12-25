//! `react-x/no-missing-key` of `eslint-plugin-react-x`: list items without a `key`, outside the arrays the preset
//! reads as records (`records.rs`).
mod records;

use super::attributes::find_attribute;
use super::{is_api, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub const RULE: &str = "react-x/no-missing-key";
const MISSING: &str = "Missing 'key' for element when rendering list.";
const FRAGMENT: &str = "Use fragment component instead of '<>' because it does not support `key`.";
const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionDeclaration", "FunctionExpression"];

fn callback_position(method: &str) -> Option<usize> {
    match method {
        "flatMap" | "map" => Some(0),
        "from" => Some(1),
        _ => None,
    }
}

/// `visitItemExpression`.
fn visit_item<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, found: &mut Vec<(Node<'s>, &'static str)>) {
    match node.kind() {
        "JSXElement" => {
            if find_attribute(scopes, node, "key").is_none() {
                found.push((node, MISSING));
            }
        }
        "JSXFragment" => found.push((node, FRAGMENT)),
        "ConditionalExpression" => {
            for branch in [node.node("consequent"), node.node("alternate")].into_iter().flatten() {
                visit_item(scopes, branch, found);
            }
        }
        "LogicalExpression" => {
            for side in [node.node("left"), node.node("right")].into_iter().flatten() {
                visit_item(scopes, side, found);
            }
        }
        _ => {}
    }
}

/// `getIteratorCallback`.
fn iterator_callback(call: Node) -> Option<Node> {
    let callee = unwrap(call.node("callee")?);
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && property.is("Identifier"))?;
    let position = callback_position(&property.name()?)?;
    call.list("arguments")
        .get(position)
        .copied()
        .flatten()
        .filter(|callback| FUNCTIONS.contains(&callback.kind()))
}

/// `getNestedReturnStatements`: the returns of the callback's own body.
fn own_returns<'v>(callback: Node<'v>, body: Node<'v>) -> Vec<Node<'v>> {
    body.subtree()
        .chain(std::iter::once(body))
        .filter(|node| node.is("ReturnStatement"))
        .filter(|node| {
            !node
                .ancestors()
                .take_while(|ancestor| *ancestor != callback && !ancestor.is("Program"))
                .any(|ancestor| FUNCTIONS.contains(&ancestor.kind()))
        })
        .collect()
}

fn visit_callback<'s>(scopes: &Scopes<'_, 's>, callback: Node<'s>, found: &mut Vec<(Node<'s>, &'static str)>) {
    let Some(body) = callback.node("body") else { return };
    if !body.is("BlockStatement") {
        visit_item(scopes, body, found);
        return;
    }
    for statement in own_returns(callback, body) {
        if let Some(argument) = statement.node("argument") {
            visit_item(scopes, argument, found);
        }
    }
}

fn is_children_to_array(context: &Context, node: Node) -> bool {
    node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| is_api(context, unwrap(callee), "Children.toArray"))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes() {
        let visited = node.is("ArrayExpression") || node.is("CallExpression");
        if !visited
            || std::iter::once(node)
                .chain(node.ancestors())
                .any(|holder| is_children_to_array(context, holder))
        {
            continue;
        }
        if node.is("ArrayExpression") {
            for element in node
                .list("elements")
                .into_iter()
                .flatten()
                .filter(|element| !element.is("SpreadElement"))
            {
                visit_item(scopes, element, &mut found);
            }
        } else if let Some(callback) = iterator_callback(node) {
            visit_callback(scopes, callback, &mut found);
        }
    }
    for (node, message) in found {
        if !records::is_record_item(scopes, node) {
            context.report_range(RULE, node.start(), Some(node.end()), message.to_string());
        }
    }
}
