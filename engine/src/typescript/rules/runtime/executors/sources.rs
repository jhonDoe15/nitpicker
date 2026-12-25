//! `executor-sources.mts`: the event sources, pipes and callbacks a `new Promise` executor settles from.
pub mod child_close;

use super::nodes::{any_inside, is_function_expression, is_promise_construction, nodes_inside};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::variable_references;
use crate::typescript::rules::security_values::{resolve_constant, string_value};
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

const LISTENERS: [&str; 6] = [
    "on",
    "once",
    "addListener",
    "addEventListener",
    "prependListener",
    "prependOnceListener",
];
const TIMERS: [&str; 13] = [
    "setTimeout",
    "setInterval",
    "setImmediate",
    "queueMicrotask",
    "nextTick",
    "requestAnimationFrame",
    "requestIdleCallback",
    "IntersectionObserver",
    "MutationObserver",
    "ResizeObserver",
    "PerformanceObserver",
    "debounce",
    "throttle",
];
const IN_PLACE: [&str; 19] = [
    "forEach",
    "map",
    "filter",
    "reduce",
    "reduceRight",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "sort",
    "toSorted",
    "from",
    "replace",
    "replaceAll",
    "push",
    "unshift",
];
const IN_PLACE_MORE: [&str; 3] = ["add", "set", "splice"];
const SAFE_EVENTS: [&str; 6] = [
    "abort",
    "exit",
    "beforeExit",
    "DOMContentLoaded",
    "readystatechange",
    "visibilitychange",
];
const PAGE_GLOBALS: [&str; 4] = ["window", "document", "globalThis", "self"];
const MAX_TEXT: usize = 40;

#[derive(Clone, PartialEq)]
pub enum Kind {
    Listener(Option<String>),
    Pipe,
    Callback,
}

/// `ExecutorSource`: the call, the text of the object it is called on (listeners and pipes) and how the message
/// names it.
pub struct Source<'v> {
    pub kind: Kind,
    pub call: Node<'v>,
    pub receiver: String,
    pub text: String,
}

/// A variable of the executor, by name, with the identifiers that reference it.
#[derive(Clone)]
pub struct Settler<'v> {
    pub name: String,
    pub references: Vec<Node<'v>>,
}

pub struct PromiseExecutor<'v> {
    pub executor: Node<'v>,
    pub resolve: Settler<'v>,
    pub rejects: bool,
    pub settlers: Vec<Settler<'v>>,
    pub sources: Vec<Source<'v>>,
}

/// `memberName` of `test-code-analysis.mts`: the property of a plain member, or a computed string literal.
pub fn member_name(node: Node) -> Option<String> {
    if !node.is("MemberExpression") {
        return None;
    }
    let property = node.node("property")?;
    if !node.flag("computed") {
        return property
            .is("Identifier")
            .then(|| property.name().map(|name| name.into_owned()))
            .flatten();
    }
    let text = property.is("Literal") && matches!(property.get("value"), Value::Text(..));
    text.then(|| property.text("value").map(|text| text.into_owned()))
        .flatten()
}

fn callee_name(callee: Node) -> String {
    if callee.is("Identifier") {
        callee.name().map(|name| name.into_owned()).unwrap_or_default()
    } else {
        member_name(callee).unwrap_or_default()
    }
}

/// `isListenerCall`.
pub fn is_listener_call(node: Node) -> bool {
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| {
            callee.is("MemberExpression") && member_name(callee).is_some_and(|name| LISTENERS.contains(&name.as_str()))
        })
}

/// `shortText`: the text of a node when it is short and on one line, else its member name or `a call`.
pub fn short_text(source: &str, node: Node) -> String {
    let text = &source[node.start() as usize..node.end() as usize];
    if text.encode_utf16().count() <= MAX_TEXT && !text.contains('\n') {
        return text.to_string();
    }
    member_name(node).unwrap_or_else(|| "a call".to_string())
}

fn is_settler(node: Option<Node>, settlers: &HashSet<String>) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().is_some_and(|name| settlers.contains(name.as_ref())))
}

fn mentions_settler(node: Node, settlers: &HashSet<String>) -> bool {
    any_inside(node, false, |inner| is_settler(Some(inner), settlers))
}

fn settling_argument(argument: Node, settlers: &HashSet<String>) -> bool {
    if is_settler(Some(argument), settlers) {
        return true;
    }
    if is_function_expression(Some(argument)) {
        return argument
            .node("body")
            .is_some_and(|body| mentions_settler(body, settlers));
    }
    let call = argument.is("CallExpression") || argument.is("NewExpression");
    call && argument
        .nodes("arguments")
        .into_iter()
        .any(|inner| is_settler(Some(inner), settlers))
}

fn is_safe_event(event: Option<&str>, receiver: Node) -> bool {
    let global = receiver.is("Identifier").then(|| receiver.name()).flatten();
    let global = global.as_deref();
    event.is_some_and(|event| {
        SAFE_EVENTS.contains(&event)
            || (event.starts_with("SIG") && global == Some("process"))
            || (event == "load" && global.is_some_and(|name| PAGE_GLOBALS.contains(&name)))
    })
}

fn listener_source<'v>(
    env: Env<'_, '_, 'v>,
    call: Node<'v>,
    callee: Node<'v>,
    settlers: &HashSet<String>,
) -> Option<Source<'v>> {
    let arguments = call.nodes("arguments");
    let event = string_value(resolve_constant(env.scopes, arguments.first().copied()));
    let object = callee.node("object")?;
    if is_safe_event(event.as_deref(), object)
        || !arguments
            .iter()
            .skip(1)
            .any(|argument| settling_argument(*argument, settlers))
    {
        return None;
    }
    let name = event
        .as_ref()
        .map_or_else(|| "...".to_string(), |event| format!("'{event}'"));
    let shown = format!(
        "{}.{}({name})",
        short_text(env.source, object),
        member_name(callee).unwrap_or_else(|| "undefined".into())
    );
    let receiver = env.source[object.start() as usize..object.end() as usize].to_string();
    Some(Source {
        kind: Kind::Listener(event),
        call,
        receiver,
        text: format!("`{shown}`"),
    })
}

fn pipe_source<'v>(
    env: Env<'_, '_, 'v>,
    call: Node<'v>,
    callee: Node<'v>,
    settlers: &HashSet<String>,
) -> Option<Source<'v>> {
    if !call
        .nodes("arguments")
        .into_iter()
        .any(|argument| mentions_settler(argument, settlers))
    {
        return None;
    }
    let object = callee.node("object")?;
    let receiver = env.source[object.start() as usize..object.end() as usize].to_string();
    Some(Source {
        kind: Kind::Pipe,
        call,
        receiver,
        text: format!("`{}.pipe(...)`", short_text(env.source, object)),
    })
}

fn source_of<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, settlers: &HashSet<String>) -> Option<Source<'v>> {
    let callee = call.node("callee")?;
    let name = callee_name(callee);
    let member = callee.is("MemberExpression");
    if member && LISTENERS.contains(&name.as_str()) {
        return listener_source(env, call, callee, settlers);
    }
    if member && name == "pipe" {
        return pipe_source(env, call, callee, settlers);
    }
    let known =
        TIMERS.contains(&name.as_str()) || IN_PLACE.contains(&name.as_str()) || IN_PLACE_MORE.contains(&name.as_str());
    if is_promise_construction(call) || known || settlers.contains(&name) {
        return None;
    }
    if !call
        .nodes("arguments")
        .into_iter()
        .any(|argument| settling_argument(argument, settlers))
    {
        return None;
    }
    Some(Source {
        kind: Kind::Callback,
        call,
        receiver: String::new(),
        text: format!("the callback passed to `{}`", short_text(env.source, callee)),
    })
}

/// The variable the executor declares for a parameter: the function's own name comes first and shadows nothing it
/// is shadowed by, so a parameter named like the function has no references.
fn settler<'v>(env: Env<'_, '_, 'v>, executor: Node<'v>, parameter: Option<Node<'v>>) -> Option<Settler<'v>> {
    let parameter = parameter.filter(|parameter| parameter.is("Identifier"))?;
    let name = parameter.name()?.into_owned();
    let own = executor.node("id").and_then(|id| id.name());
    if executor.is("FunctionExpression") && own.as_deref() == Some(name.as_str()) {
        return Some(Settler {
            name,
            references: Vec::new(),
        });
    }
    let Some(symbol) = env.scopes.variable_named(parameter) else {
        return (name == "this").then_some(Settler {
            name,
            references: Vec::new(),
        });
    };
    let references = variable_references(env, parameter, symbol)
        .into_iter()
        .map(|reference| reference.identifier)
        .collect();
    Some(Settler { name, references })
}

/// `parameterVariable`'s references for a parameter of any function.
pub fn parameter_references<'v>(
    env: Env<'_, '_, 'v>,
    function: Node<'v>,
    parameter: Node<'v>,
) -> Option<Vec<Node<'v>>> {
    settler(env, function, Some(parameter)).map(|found| found.references)
}

/// `promiseExecutor`: the executor of a `new Promise`, the variables it settles with and what it waits on.
pub fn promise_executor<'v>(env: Env<'_, '_, 'v>, construction: Node<'v>) -> Option<PromiseExecutor<'v>> {
    if !is_promise_construction(construction) {
        return None;
    }
    let executor = construction.list("arguments").first().copied().flatten()?;
    let parameters = executor.nodes("params");
    let resolve = settler(env, executor, parameters.first().copied())?;
    let reject = settler(env, executor, parameters.get(1).copied());
    let rejects = reject.as_ref().is_some_and(|reject| !reject.references.is_empty());
    let mut names: HashSet<String> = HashSet::new();
    names.insert(resolve.name.clone());
    names.extend(reject.as_ref().map(|reject| reject.name.clone()));
    let body = executor.node("body")?;
    let sources: Vec<Source> = nodes_inside(body, false)
        .into_iter()
        .filter(|node| node.is("CallExpression") || node.is("NewExpression"))
        .filter_map(|call| source_of(env, call, &names))
        .collect();
    if sources.is_empty() {
        return None;
    }
    let mut settlers = vec![Settler {
        name: resolve.name.clone(),
        references: resolve.references.clone(),
    }];
    settlers.extend(reject);
    Some(PromiseExecutor {
        executor,
        resolve,
        rejects,
        settlers,
        sources,
    })
}
