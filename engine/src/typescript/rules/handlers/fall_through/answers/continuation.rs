//! Answers through a continuation: `next()`, `done(error)` and callbacks that are the last parameter.
use super::super::File;
use super::super::conditions::is_nullish;
use super::{Weight, parameter_place};
use crate::typescript::rules::handlers::walk::{enclosing_function, named_member};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const STEPS: [&str; 2] = ["next", "done"];
const CALLBACKS: [&str; 2] = ["callback", "cb"];
const KEEPERS: [&str; 12] = [
    "on",
    "once",
    "off",
    "addListener",
    "addEventListener",
    "prependListener",
    "subscribe",
    "add",
    "push",
    "unshift",
    "set",
    "then",
];
const TIMERS: [&str; 5] = ["setTimeout", "setInterval", "setImmediate", "requestAnimationFrame", "queueMicrotask"];

/// The function whose last parameter the identifier names, when it is named as a continuation.
pub fn owner<'s>(file: &File<'_, '_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let name = identifier.name().filter(|_| identifier.is("Identifier"))?;
    if !STEPS.contains(&name.as_ref()) && !CALLBACKS.contains(&name.as_ref()) {
        return None;
    }
    let (function, place) = parameter_place(file, identifier)?;
    (place + 1 == function.list("params").len()).then_some(function)
}

pub fn is_error_name(name: &str) -> bool {
    let name = name.trim_start_matches('_').to_ascii_lowercase();
    name == "e" || name.ends_with("err") || name.ends_with("error") || name.ends_with("exception")
}

fn is_error<'s>(file: &File<'_, '_, 's>, value: Node<'s>) -> bool {
    match value.kind() {
        "NewExpression" => true,
        "Identifier" => {
            let caught = file.definition(value).is_some_and(|definition| definition.kind == DefKind::CatchClause);
            caught || value.name().is_some_and(|name| is_error_name(&name))
        }
        "MemberExpression" => named_member(value).is_some_and(|name| is_error_name(&name)),
        "CallExpression" => value
            .node("callee")
            .and_then(|callee| named_member(callee).or(callee.name().map(|name| name.into_owned())))
            .is_some_and(|name| is_error_name(&name)),
        _ => false,
    }
}

fn is_literal(value: Node) -> bool {
    value.is("Literal") || value.is("TemplateLiteral") || is_nullish(value)
}

/// Whether the function keeps the callback for later calls: a listener, a timer or an entry of a list.
fn is_kept<'s>(function: Node<'s>, name: &str) -> bool {
    let keeps = |call: &Node<'s>| {
        let Some(callee) = call.node("callee").filter(|_| call.is("CallExpression")) else { return false };
        match named_member(callee) {
            Some(method) => KEEPERS.contains(&method.as_str()),
            None => callee.name().is_some_and(|name| TIMERS.contains(&name.as_ref())),
        }
    };
    let passes = |argument: Node<'s>| {
        std::iter::once(argument)
            .chain(argument.subtree())
            .any(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
    };
    function.subtree().filter(keeps).any(|call| call.nodes("arguments").into_iter().any(passes))
}

/// How much a call of a continuation says, when it is the final answer at all.
pub fn weight<'s>(file: &File<'_, '_, 's>, call: Node<'s>, callee: Node<'s>) -> Option<Weight> {
    let function = owner(file, callee)?;
    let name = callee.name()?;
    let first = call.nodes("arguments").first().copied();
    if first.is_some_and(|value| is_error(file, value)) {
        return Some(Weight::Refusal);
    }
    if enclosing_function(call) != Some(function) || is_kept(function, &name) {
        return None;
    }
    let is_awaited = call.parent().is_some_and(|parent| parent.is("AwaitExpression"));
    if first.is_none() && is_awaited {
        return None;
    }
    let decides = STEPS.contains(&name.as_ref()) || first.is_none_or(is_literal);
    decides.then_some(Weight::Plain)
}
