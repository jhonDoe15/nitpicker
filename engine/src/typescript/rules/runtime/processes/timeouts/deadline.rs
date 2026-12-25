//! `process-timeout-options.mts`: the options argument of a process call and whether they give it a deadline.
use super::keys::{is_null_literal, property_key_name};
use super::mutations::options_may_change;
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node};
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::support::view::Node;

const ASSERTION_FORMS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];

#[derive(Clone, Copy)]
enum OptionValue<'v> {
    Missing,
    Unknown,
    Node(Node<'v>),
}

struct Entry<'v> {
    node: Option<Node<'v>>,
    ancestors: Vec<Node<'v>>,
}

/// `resolvedThrough` with the assertion forms: constants followed and `as`, `satisfies` and `!` looked through.
pub fn resolved_through<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Option<Node<'v>> {
    let mut current = env.resolve_constant(node);
    while let Some(inner) = current.and_then(|current| wrapped_expression(current, &ASSERTION_FORMS)) {
        current = env.resolve_constant(Some(inner));
    }
    current
}

fn is_undefined(env: Env<'_, '_, '_>, node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("Identifier") && node.name().as_deref() == Some("undefined") && env.undeclared(node, "undefined")
    })
}

fn is_nothing(env: Env<'_, '_, '_>, node: Option<Node>) -> bool {
    is_undefined(env, node) || node.is_some_and(is_null_literal)
}

fn property_value<'v>(property: Node<'v>, previous: OptionValue<'v>, key: &str) -> OptionValue<'v> {
    let name = property_key_name(property);
    if name.as_deref() == Some(key) {
        return property.node("value").map_or(OptionValue::Missing, OptionValue::Node);
    }
    if property.flag("computed") && name.is_none() {
        OptionValue::Unknown
    } else {
        previous
    }
}

fn expand_options<'v>(env: Env<'_, '_, 'v>, entry: &Entry<'v>, call: Node<'v>) -> (bool, Vec<Entry<'v>>) {
    let expression = match entry.node {
        Some(node) if node.is("SpreadElement") => node.node("argument"),
        node => node,
    };
    let value = resolved_through(env, expression);
    if options_may_change(env, expression, call) {
        return (true, Vec::new());
    }
    if let Some(object) = value.filter(|value| value.is("ObjectExpression") && !entry.ancestors.contains(value)) {
        let ancestors: Vec<Node> = entry.ancestors.iter().copied().chain(std::iter::once(object)).collect();
        let properties = object.nodes("properties").into_iter().map(|property| Entry {
            node: Some(property),
            ancestors: ancestors.clone(),
        });
        return (false, properties.collect());
    }
    let unknown = value.is_some_and(|value| !is_undefined(env, Some(value)) && !is_null_literal(value));
    (unknown, Vec::new())
}

fn read_option<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, options: Option<Node<'v>>, key: &str) -> OptionValue<'v> {
    let mut pending = vec![Entry {
        node: options,
        ancestors: Vec::new(),
    }];
    let mut value = OptionValue::Missing;
    let mut index = 0;
    while index < pending.len() {
        if let Some(property) = pending[index].node.filter(|node| node.is("Property")) {
            value = property_value(property, value, key);
        } else {
            let (unknown, properties) = expand_options(env, &pending[index], call);
            if unknown {
                value = OptionValue::Unknown;
            }
            for (offset, entry) in properties.into_iter().enumerate() {
                pending.insert(index + 1 + offset, entry);
            }
        }
        index += 1;
    }
    value
}

fn is_argument_list<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    let value = resolved_through(env, node);
    value.is_some_and(|value| value.is("ArrayExpression")) || is_nothing(env, value)
}

/// `optionsArgument`: the options of a call, unless that argument is a callback.
pub fn options_argument<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, command_only: bool) -> Option<Node<'v>> {
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten();
    let options = if command_only {
        argument(1)
    } else if argument(2).is_some() {
        argument(2)
    } else if is_argument_list(env, argument(1)) {
        None
    } else {
        argument(1)
    };
    let callback =
        resolved_through(env, options).is_some_and(is_function_node) || env.resolve_function(options).is_some();
    if callback { None } else { options }
}

fn timeout_missing<'v>(env: Env<'_, '_, 'v>, timeout: Option<Node<'v>>) -> bool {
    let Some(timeout) = timeout else { return true };
    let value = resolved_through(env, Some(timeout));
    if is_undefined(env, value) {
        return true;
    }
    env.constant_number(value)
        .is_some_and(|number| !number.is_finite() || number <= 0.0)
}

fn signal_missing<'v>(env: Env<'_, '_, 'v>, signal: OptionValue<'v>) -> bool {
    match signal {
        OptionValue::Missing => true,
        OptionValue::Unknown => false,
        OptionValue::Node(node) => is_nothing(env, resolved_through(env, Some(node))),
    }
}

/// `lacksDeadline`: a call whose options give no positive timeout and none of the signal options.
pub fn lacks_deadline<'v>(
    env: Env<'_, '_, 'v>,
    call: Node<'v>,
    options: Option<Node<'v>>,
    signal_keys: &[&str],
) -> bool {
    if call
        .list("arguments")
        .into_iter()
        .flatten()
        .any(|argument| argument.is("SpreadElement"))
    {
        return false;
    }
    let timeout = match read_option(env, call, options, "timeout") {
        OptionValue::Unknown => return false,
        OptionValue::Missing => None,
        OptionValue::Node(node) => Some(node),
    };
    if !timeout_missing(env, timeout) {
        return false;
    }
    signal_keys
        .iter()
        .all(|key| signal_missing(env, read_option(env, call, options, key)))
}
