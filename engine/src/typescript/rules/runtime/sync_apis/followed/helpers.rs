//! `request-handlers/helper-calls.mts`: a function of the file that blocks and that a request handler reaches.
use super::super::contexts::{Enclosing, HandlerFacts, bound_variable, is_callback_of, is_request_handler};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::react::{is_function, name_of};
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const KEEPING_OPERATORS: [&str; 2] = ["??=", "||="];

pub fn is_kept_in_place(node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        ancestor.is("AssignmentExpression")
            && ancestor
                .text("operator")
                .is_some_and(|operator| KEEPING_OPERATORS.contains(&operator.as_ref()))
    })
}

fn written(node: Node) -> Option<Node> {
    if node.is("AssignmentExpression") {
        return node.node("left");
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    let setter = callee
        .node("property")
        .is_some_and(|property| property.is("Identifier") && name_of(Some(property)).as_deref() == Some("set"));
    callee.node("object").filter(|_| setter)
}

fn is_outside<'v>(env: Env<'_, '_, 'v>, target: Node<'v>, function: Node<'v>) -> bool {
    let mut root = target;
    while root.is("MemberExpression") {
        let Some(object) = root.node("object") else {
            return false;
        };
        root = object;
    }
    if root.is("ThisExpression") {
        return true;
    }
    if !root.is("Identifier") {
        return false;
    }
    let declared = variable_of(env.scopes, root).and_then(|_| defs(env.scopes, root).into_iter().next());
    declared.is_none_or(|definition| !definition.name.ancestors().any(|ancestor| ancestor == function))
}

fn writes_state<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    function
        .descendants()
        .into_iter()
        .any(|node| written(node).is_some_and(|target| is_outside(env, target, function)))
}

struct Step<'v> {
    handled: bool,
    function: Node<'v>,
}

fn owner_of<'v>(node: Node<'v>, facts: &HandlerFacts) -> Option<Step<'v>> {
    for function in node.ancestors().filter(|ancestor| is_function(*ancestor)) {
        if is_request_handler(function, facts) {
            return Some(Step {
                handled: true,
                function,
            });
        }
        if !is_callback_of(function) {
            return Some(Step {
                handled: false,
                function,
            });
        }
    }
    None
}

fn callers_of<'v>(
    env: Env<'_, '_, 'v>,
    function: Node<'v>,
    facts: &HandlerFacts,
    ignored: &impl Fn(Node<'v>) -> bool,
) -> Vec<Step<'v>> {
    let Some(variable) = bound_variable(env, function) else {
        return Vec::new();
    };
    if writes_state(env, function) {
        return Vec::new();
    }
    symbol_references(env, function, variable)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter_map(|identifier| {
            identifier
                .parent()
                .filter(|call| call.is("CallExpression") && call.node("callee") == Some(identifier))
        })
        .filter(|call| !is_kept_in_place(*call) && !ignored(*call))
        .filter_map(|call| owner_of(call, facts))
        .collect()
}

/// `reachedFromHandler`: the function that blocks, when a request handler reaches it through calls of the file.
pub fn reached_from_handler<'v>(
    env: Env<'_, '_, 'v>,
    node: Node<'v>,
    facts: &HandlerFacts,
    ignored: impl Fn(Node<'v>) -> bool,
) -> Option<Enclosing<'v>> {
    let start = owner_of(node, facts).filter(|step| !step.handled && !is_kept_in_place(node))?;
    let mut pending = vec![start.function];
    let mut seen = HashSet::from([start.function.index]);
    let mut index = 0;
    while index < pending.len() {
        for caller in callers_of(env, pending[index], facts, &ignored) {
            if caller.handled {
                return Some(Enclosing {
                    is_async: false,
                    function: start.function,
                });
            }
            if seen.insert(caller.function.index) {
                pending.push(caller.function);
            }
        }
        index += 1;
    }
    None
}
