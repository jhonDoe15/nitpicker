//! `sites/carried-rows.mts` and `parallelPattern`: rows that come back through a callback, a pipe, a generator or a
//! list of queries that run at the same time.
use crate::typescript::rules::queries::chains::next_step;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::queries::order::uses::{first_argument, later_references};
use crate::typescript::rules::security_values::{
    call_name, defs, is_function_node, member_name, resolve_constant, static_key, string_value, unwrapped,
};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const THEN: &str = "then";
const OTHER_RESULTS: [&str; 12] = [
    THEN,
    "catch",
    "every",
    "filter",
    "finally",
    "find",
    "findIndex",
    "flatMap",
    "forEach",
    "map",
    "reduce",
    "some",
];
const PASSING_STEPS: [&str; 12] = [
    "annotateLogs",
    "catchAll",
    "catchTag",
    "catchTags",
    "mapError",
    "orDie",
    "provide",
    "provideService",
    "retry",
    "tapError",
    "timeout",
    "withSpan",
];

const COMPARISONS: [&str; 4] = ["<", "<=", ">", ">="];

static BOUNDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\$?(?:gt|lt)e?|(?:More|Less)Than(?:OrEqual)?|offset|skip|cursor)$").expect("pattern")
});
static BEFORE_BOUND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:(?:^|[^<>-])>=?|<=?|(?-u:\b)(?:offset|OFFSET))[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]*$").expect("pattern")
});

/// `isWait`: `await` or `yield*`.
pub fn is_wait(node: Node) -> bool {
    node.is("AwaitExpression") || (node.is("YieldExpression") && node.flag("delegate"))
}

fn called_with(argument: Node) -> Option<Node> {
    argument
        .parent()
        .filter(|call| call.is("CallExpression") && first_argument(*call) == Some(argument))
}

fn returning_callback(site: Node) -> Option<Node> {
    let parent = site.parent()?;
    let callback = if parent.is("ReturnStatement") {
        parent.ancestors().find(|ancestor| is_function_node(*ancestor))?
    } else {
        parent
    };
    Some(callback).filter(|callback| is_function_node(*callback))
}

/// `thenCall`: the `then` call that gives on what its callback returns.
pub fn then_call(site: Node) -> Option<Node> {
    let call = called_with(returning_callback(site)?)?;
    Some(call).filter(|call| call_name(*call).as_deref() == Some(THEN) && next_step(*call).is_none())
}

/// `isFunctionValue`: a function, or a name that stands for one.
fn is_function_value<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let value = resolve_constant(scopes, Some(node)).unwrap_or(node);
    if is_function_node(value) {
        return true;
    }
    let declared = if value.is("Identifier") {
        defs(scopes, value)
    } else {
        Vec::new()
    };
    matches!(declared.as_slice(), [only] if only.kind == DefKind::FunctionName)
}

fn is_bound_name(name: Option<String>) -> bool {
    name.is_some_and(|name| BOUNDS.is_match(&name))
}

fn raw_text(quasi: Node) -> String {
    match quasi.get("value") {
        Value::Node(index) => quasi
            .view
            .at(index)
            .text("raw")
            .map(|text| text.into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// `isPageBound`: a filter or an offset says with this value where a page of rows starts.
fn is_page_bound(value: Node) -> bool {
    let Some(parent) = value.parent() else { return false };
    match parent.kind() {
        "TemplateLiteral" => {
            let at = parent
                .nodes("expressions")
                .iter()
                .position(|expression| *expression == value);
            at.and_then(|at| parent.nodes("quasis").get(at).copied())
                .is_some_and(|before| BEFORE_BOUND.is_match(&raw_text(before)))
        }
        "Property" => parent.node("value") == Some(value) && is_bound_name(static_key(parent)),
        "CallExpression" => {
            let compared = || {
                parent
                    .nodes("arguments")
                    .into_iter()
                    .any(|argument| string_value(Some(argument)).is_some_and(|text| COMPARISONS.contains(&&*text)))
            };
            parent.node("callee") != Some(value) && (is_bound_name(call_name(parent)) || compared())
        }
        _ => false,
    }
}

/// `readsPages`: a parameter says where a page of rows starts, so that the callback runs once for each page.
fn reads_pages<'s>(scopes: &Scopes<'_, 's>, callback: Node<'s>) -> bool {
    let names = callback
        .nodes("params")
        .into_iter()
        .flat_map(|parameter| std::iter::once(parameter).chain(parameter.descendants()))
        .filter(|node| node.is("Identifier"));
    let read = names
        .filter(|name| defs(scopes, *name).iter().any(|definition| definition.name == *name))
        .flat_map(|name| later_references(scopes, name));
    read.filter(|reference| reference.read).any(|reference| {
        let above = reference
            .identifier
            .ancestors()
            .take_while(|ancestor| *ancestor != callback);
        std::iter::once(reference.identifier).chain(above).any(is_page_bound)
    })
}

/// `carrierCall`: the call that runs a callback and gives on the rows it returns.
pub fn carrier_call<'s>(scopes: &Scopes<'_, 's>, site: Node<'s>) -> Option<Node<'s>> {
    let callback = returning_callback(site)?;
    let tried = callback
        .parent()
        .filter(|holder| holder.is("Property") && static_key(*holder).as_deref() == Some("try"));
    let argument = match tried {
        Some(holder) => holder.parent()?,
        None => callback,
    };
    let call = called_with(argument)
        .filter(|call| !call_name(*call).is_some_and(|name| OTHER_RESULTS.contains(&name.as_str())))?;
    let shares = call
        .nodes("arguments")
        .into_iter()
        .skip(1)
        .any(|other| is_function_value(scopes, other));
    Some(call).filter(|_| !shares && !reads_pages(scopes, callback))
}

/// `calledName`.
pub fn called_name(node: Node) -> Option<String> {
    Some(node).filter(|node| node.is("CallExpression")).and_then(call_name)
}

/// `changingStep`: the first step of a pipe that can make something else of the rows.
fn changing_step(pipe: Node) -> Option<Node> {
    pipe.nodes("arguments").into_iter().find(|step| {
        let name = if step.is("MemberExpression") {
            member_name(*step)
        } else {
            called_name(*step)
        };
        !name.is_some_and(|name| PASSING_STEPS.contains(&name.as_str()))
    })
}

/// `isPassedOn`.
pub fn is_passed_on(pipe: Node) -> bool {
    changing_step(pipe).is_none() && next_step(pipe).is_none()
}

/// `mappingCallback`.
pub fn mapping_callback(pipe: Node) -> Option<Node> {
    changing_step(pipe)
        .filter(|step| called_name(*step).as_deref() == Some("map"))
        .and_then(first_argument)
}

/// `namespaceMember`: the method that a call takes from `owner`.
fn method_of(call: Node, owner: &str) -> Option<String> {
    let callee = call
        .node("callee")
        .filter(|_| call.is("CallExpression"))
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"))?;
    Some(callee)
        .filter(|callee| is_identifier(callee.node("object").map(unwrapped), owner))
        .and_then(member_name)
}

/// `isSettledList`: the query is in the list of `Promise.allSettled([..])`.
pub fn is_settled_list(site: Node) -> bool {
    site.parent()
        .and_then(|list| list.parent())
        .and_then(|call| method_of(call, "Promise"))
        .as_deref()
        == Some("allSettled")
}

/// `allCall`: `Promise.all([..])`, `Promise.allSettled([..])` or `Effect.all([..])`.
fn all_call(call: Node) -> Option<Node> {
    let promised = method_of(call, "Promise");
    let parallel = matches!(promised.as_deref(), Some("all" | "allSettled"))
        || method_of(call, "Effect").as_deref() == Some("all");
    Some(call).filter(|_| parallel)
}

/// `parallelPattern`: the name that `const [a, b] = await Promise.all([...])` gives the query.
pub fn parallel_pattern<'s>(scopes: &Scopes<'_, 's>, site: Node<'s>) -> Option<Node<'s>> {
    let list = site.parent().filter(|list| list.is("ArrayExpression"))?;
    let all = list.parent().and_then(all_call)?;
    let waited = carrier_call(scopes, all)
        .unwrap_or(all)
        .parent()
        .filter(|waited| is_wait(*waited))?;
    let declarator = outer_of(waited)
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator"))?;
    let pattern = declarator.node("id").filter(|id| id.is("ArrayPattern"))?;
    let index = list
        .list("elements")
        .iter()
        .position(|element| *element == Some(site))?;
    pattern.list("elements").get(index).copied().flatten()
}
