//! `no-shared-stateful-regex`: a regex with the `g` or `y` flag reused across `test()`, `exec()` or sticky `match()` calls.
//! Ported from `no-shared-stateful-regex.mts` and `regex-bindings.mts`.
mod flow;
mod held;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::view::Node;
use flow::{are_exclusive, enclosing_scope, is_in_loop_without, is_loop_condition};
use held::{Held, held_regex};
use std::borrow::Cow;

const RULE: &str = "no-shared-stateful-regex";

struct Use<'v> {
    node: Node<'v>,
    method: String,
    target: Node<'v>,
    key: Node<'v>,
    held: Held<'v>,
    scope: Option<Node<'v>>,
}

struct Reset<'v> {
    key: Node<'v>,
    scope: Option<Node<'v>>,
}

fn method_name(callee: Node) -> Option<String> {
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    property.name().map(Cow::into_owned)
}

fn regex_argument<'v>(call: Node<'v>, method: &str) -> Option<Node<'v>> {
    match method {
        "test" | "exec" => call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(|callee| callee.node("object")),
        "match" | "replace" => call.list("arguments").first().copied().flatten(),
        _ => None,
    }
}

fn is_shared(uses: &[Use], index: usize) -> bool {
    let current = &uses[index];
    enclosing_scope(current.held.creation) != current.scope
        || is_in_loop_without(current.node, current.scope, current.held.creation)
        || uses.iter().enumerate().any(|(at, other)| {
            at != index
                && other.key == current.key
                && other.scope == current.scope
                && other.node.end() <= current.node.start()
                && !are_exclusive(other.node, current.node)
        })
}

fn message(name: &str, method: &str, flag: char) -> String {
    format!(
        "Create the regex where it is used, drop `{flag}` when one match is enough, or walk every match with `text.matchAll(pattern)`, which leaves `pattern` untouched. `{name}` has the `{flag}` flag and is reused across calls, so `{method}()` starts at the `lastIndex` the previous call left and the result depends on call order."
    )
}

pub fn no_shared_stateful_regex(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut uses: Vec<Use> = Vec::new();
    let mut resets: Vec<Reset> = Vec::new();
    for node in view.nodes() {
        if node.is("CallExpression") {
            let Some(method) = node.node("callee").and_then(method_name) else {
                continue;
            };
            let Some(target) = regex_argument(node, &method) else {
                continue;
            };
            let Some(held) = held_regex(scopes, target) else {
                continue;
            };
            if matches!(method.as_str(), "match" | "replace") && held.flag != 'y' {
                continue;
            }
            uses.push(Use {
                node,
                method,
                target,
                key: held.creation,
                held,
                scope: enclosing_scope(node),
            });
        } else if node.is("AssignmentExpression") {
            let Some(left) = node
                .node("left")
                .filter(|left| left.is("MemberExpression") && method_name(*left).as_deref() == Some("lastIndex"))
            else {
                continue;
            };
            if let Some(held) = left.node("object").and_then(|object| held_regex(scopes, object)) {
                resets.push(Reset {
                    key: held.creation,
                    scope: enclosing_scope(node),
                });
            }
        }
    }
    let mut found = Vec::new();
    for (index, current) in uses.iter().enumerate() {
        let reset = resets
            .iter()
            .any(|reset| reset.key == current.key && reset.scope == current.scope);
        if !is_loop_condition(current.node) && !reset && is_shared(&uses, index) {
            let target = unwrapped(current.target);
            let name = &text[target.start() as usize..target.end() as usize];
            found.push((
                current.node.start(),
                current.node.end(),
                message(name, &current.method, current.held.flag),
            ));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
