//! `optionsArgument` of `process-timeout-options.mts`: the options argument of a child process call.
use super::option_lookup::{is_null_literal, resolved_through};
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node};
use crate::typescript::rules::support::view::Node;

/// `isUndefined`: the global `undefined`.
pub fn is_undefined(env: Env<'_, '_, '_>, node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("Identifier") && node.name().as_deref() == Some("undefined") && env.undeclared(node, "undefined")
    })
}

pub fn is_argument_list<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    let value = resolved_through(env, node);
    value.is_some_and(|value| value.is("ArrayExpression"))
        || is_undefined(env, value)
        || value.is_some_and(is_null_literal)
}

fn candidate<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, command_only: bool) -> Option<Node<'v>> {
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten();
    if command_only || argument(2).is_some() {
        return if command_only { argument(1) } else { argument(2) };
    }
    if is_argument_list(env, argument(1)) {
        None
    } else {
        argument(1)
    }
}

/// `optionsArgument`: the options of a call, none when the argument is a callback.
pub fn options_argument<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, command_only: bool) -> Option<Node<'v>> {
    let options = candidate(env, call, command_only);
    let callback =
        resolved_through(env, options).is_some_and(is_function_node) || env.resolve_function(options).is_some();
    if callback { None } else { options }
}
