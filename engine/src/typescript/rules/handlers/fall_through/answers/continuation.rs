//! Answers through a continuation: `next()`, `done(error)` and callbacks that are the last parameter.
use super::super::conditions::{bare, is_nullish};
use super::super::{File, enclosing_statement};
use super::{Weight, parameter_place};
use crate::typescript::rules::handlers::walk::{enclosing_function, named_member};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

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
const TIMERS: [&str; 5] = [
    "setTimeout",
    "setInterval",
    "setImmediate",
    "requestAnimationFrame",
    "queueMicrotask",
];

/// The function whose last parameter the identifier names, when it is named as a continuation. The `done` of
/// `pool.connect((err, client, done) => ..)` only gives the client back.
pub fn owner<'s>(file: &File<'_, '_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let name = identifier.name().filter(|_| identifier.is("Identifier"))?;
    if !STEPS.contains(&name.as_ref()) && !CALLBACKS.contains(&name.as_ref()) {
        return None;
    }
    let (function, place) = parameter_place(file, identifier)?;
    let params = function.nodes("params");
    let gives_back = name == "done" && place > 0 && is_identifier(params.get(place - 1).copied(), "client");
    (place + 1 == params.len() && !gives_back).then_some(function)
}

/// The call in `callback && callback(error)`, where the condition only asks for the callback.
pub fn guarded_call(node: Node) -> Option<Node> {
    let is_guard = node.is("LogicalExpression") && node.text("operator").as_deref() == Some("&&");
    let call = node
        .node("right")
        .map(bare)
        .filter(|call| is_guard && call.is("CallExpression"))?;
    let name = call.node("callee").filter(|callee| callee.is("Identifier"))?.name()?;
    let left = node.node("left")?;
    let asks_for_it = std::iter::once(left)
        .chain(left.subtree())
        .filter(|inner| inner.is("Identifier"))
        .all(|inner| inner.name().as_deref() == Some(&name));
    asks_for_it.then_some(call)
}

pub fn is_error_name(name: &str) -> bool {
    let name = name.trim_start_matches('_').to_ascii_lowercase();
    matches!(name.as_str(), "e" | "er" | "ex")
        || ["err", "error", "exception", "failure"]
            .iter()
            .any(|ending| name.ends_with(ending))
}

/// `{ errorCode: 2, text }`: an object with a filled entry that is named after an error.
fn describes_error(object: Node) -> bool {
    object.nodes("properties").into_iter().any(|property| {
        let key = property.node("key").filter(|_| property.is("Property"));
        let name = key
            .and_then(|key| key.name().or_else(|| key.text("value")))
            .unwrap_or_default();
        let is_filled = property.node("value").is_some_and(|value| {
            !is_nullish(value)
                && !(value.is("ArrayExpression") && value.nodes("elements").is_empty())
                && !(value.is("Literal") && value.text("raw").as_deref() == Some("false"))
        });
        is_filled && (name == "err" || name.to_ascii_lowercase().contains("error"))
    })
}

/// Whether a value is an error by what it holds or by its name: `error`, `result.error`, a caught one.
pub fn names_error<'s>(file: &File<'_, '_, 's>, value: Node<'s>) -> bool {
    match value.kind() {
        "Identifier" => {
            let caught = file
                .definition(value)
                .is_some_and(|definition| definition.kind == DefKind::CatchClause);
            caught || value.name().is_some_and(|name| is_error_name(&name))
        }
        "MemberExpression" => named_member(value).is_some_and(|name| is_error_name(&name)),
        _ => false,
    }
}

fn is_error<'s>(file: &File<'_, '_, 's>, value: Node<'s>) -> bool {
    match value.kind() {
        "NewExpression" => true,
        "ObjectExpression" => describes_error(value),
        "CallExpression" => value
            .node("callee")
            .and_then(|callee| named_member(callee).or(callee.name().map(Cow::into_owned)))
            .is_some_and(|name| is_error_name(&name)),
        _ => names_error(file, value),
    }
}

/// A text or another plain value, also a text put together with `+`.
fn is_literal(value: Node) -> bool {
    let is_joined = value.is("BinaryExpression")
        && value.text("operator").as_deref() == Some("+")
        && [value.node("left"), value.node("right")]
            .into_iter()
            .flatten()
            .any(is_literal);
    is_joined || value.is("Literal") || value.is("TemplateLiteral") || is_nullish(value)
}

/// Whether the function keeps the callback for later calls: a listener, a timer or an entry of a list. The `next` of a
/// middleware has one answer to give, also where a listener calls it.
fn is_kept<'s>(function: Node<'s>, name: &str) -> bool {
    if name == "next" {
        return false;
    }
    let keeps = |call: &Node<'s>| {
        let Some(callee) = call.node("callee").filter(|_| call.is("CallExpression")) else {
            return false;
        };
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
    function
        .subtree()
        .filter(keeps)
        .any(|call| call.nodes("arguments").into_iter().any(passes))
}

/// Whether the function calls the callback for each of many things: in a loop that goes on after the call.
fn is_called_often<'s>(file: &File<'_, '_, 's>, function: Node<'s>, name: &str) -> bool {
    let leaves = |statement: Node<'s>| {
        let after = statement
            .parent()
            .filter(|parent| parent.is("BlockStatement"))
            .and_then(|block| {
                block
                    .nodes("body")
                    .into_iter()
                    .skip_while(|sibling| *sibling != statement)
                    .nth(1)
            });
        statement.is("ReturnStatement")
            || after.is_some_and(|next| next.is("ReturnStatement") || next.is("BreakStatement"))
    };
    function.subtree().any(|call| {
        call.is("CallExpression")
            && is_identifier(call.node("callee"), name)
            && enclosing_function(call) == Some(function)
            && !call
                .nodes("arguments")
                .first()
                .is_some_and(|first| is_error(file, *first))
            && call
                .ancestors()
                .take_while(|parent| *parent != function)
                .any(|parent| is_loop(parent))
            && !enclosing_statement(call).is_some_and(leaves)
    })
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
    let is_step = STEPS.contains(&name.as_ref());
    if !is_step && is_called_often(file, function, &name) {
        return None;
    }
    let decides = is_step || first.is_none_or(is_literal);
    decides.then_some(Weight::Plain)
}

pub fn is_loop(node: Node) -> bool {
    LOOPS.contains(&node.kind())
}

pub const LOOPS: [&str; 5] = [
    "WhileStatement",
    "DoWhileStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
];
