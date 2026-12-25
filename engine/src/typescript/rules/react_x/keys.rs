//! `react-x/no-duplicate-key` of `eslint-plugin-react-x`: the keys of sibling elements, and a literal key on the
//! element a `map` callback returns.
use super::render::{find_parent, is_function};
use super::unwrap;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, Value};

pub const RULE: &str = "react-x/no-duplicate-key";

const MESSAGE: &str = "The 'key' prop must be unique to its sibling elements.";

struct Keyed<'v> {
    root: Node<'v>,
    duplicate: bool,
    keys: Vec<Node<'v>>,
}

/// `Compare.isEqual` on two attribute values: only two literals with the same value are equal.
fn same_value(a: Node, b: Node) -> bool {
    if !a.is("Literal") || !b.is("Literal") {
        return false;
    }
    match (a.get("value"), b.get("value")) {
        (Value::Text(..), Value::Text(..)) => a.text("value") == b.text("value"),
        (Value::Number(x), Value::Number(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        _ => false,
    }
}

fn is_map_call(node: Node) -> bool {
    let Some(callee) = node.node("callee").map(unwrap).filter(|_| node.is("CallExpression")) else {
        return false;
    };
    callee.is("MemberExpression")
        && callee
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("map"))
}

/// `Traverse.findParent(node, Check.isFunction, (n) => n === stop)`.
fn function_before<'v>(node: Node<'v>, stop: Option<Node<'v>>) -> Option<Node<'v>> {
    for ancestor in node.ancestors() {
        if Some(ancestor) == stop {
            return None;
        }
        if is_function(ancestor) {
            return Some(ancestor);
        }
        if ancestor.is("Program") {
            return None;
        }
    }
    None
}

fn record<'v>(entries: &mut Vec<Keyed<'v>>, root: Node<'v>, entry: impl FnOnce(Option<&Keyed<'v>>) -> Keyed<'v>) {
    match entries.iter().position(|keyed| keyed.root == root) {
        Some(at) => entries[at] = entry(Some(&entries[at])),
        None => entries.push(entry(None)),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if !context.file.text.contains("key=") {
        return;
    }
    let mut entries: Vec<Keyed> = Vec::new();
    for attribute in view.nodes().filter(|node| node.is("JSXAttribute")) {
        if !attribute
            .node("name")
            .is_some_and(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("key"))
        {
            continue;
        }
        let Some(element) = attribute.parent().and_then(|opening| opening.parent()) else {
            continue;
        };
        let Some(parent) = element.parent() else { continue };
        if matches!(parent.kind(), "ArrayExpression" | "JSXElement" | "JSXFragment") {
            record(&mut entries, parent, |previous| {
                let keys: Vec<Node> = previous.map(|keyed| keyed.keys.clone()).unwrap_or_default();
                let value = attribute.node("value");
                let duplicate = keys
                    .iter()
                    .any(|key| key.node("value").zip(value).is_some_and(|(a, b)| same_value(a, b)));
                let keys = keys.into_iter().chain([attribute]).collect();
                Keyed {
                    root: parent,
                    duplicate,
                    keys,
                }
            });
            continue;
        }
        let call = find_parent(element, is_map_call);
        let Some(callback) = function_before(element, call) else {
            continue;
        };
        let Some(call) = call else { continue };
        if call.nodes("arguments").first().map(|first| unwrap(*first)) != Some(callback) {
            continue;
        }
        let duplicate = attribute.node("value").is_some_and(|value| value.is("Literal"));
        record(&mut entries, call, |_| Keyed {
            root: call,
            duplicate,
            keys: vec![attribute],
        });
    }
    for keyed in entries.into_iter().filter(|keyed| keyed.duplicate) {
        for key in keyed.keys {
            context.report_range(RULE, key.start(), Some(key.end()), MESSAGE.to_string());
        }
    }
}
