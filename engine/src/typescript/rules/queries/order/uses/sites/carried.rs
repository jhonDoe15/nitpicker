//! `sites/carried-rows.mts` and `parallelPattern`: rows that come back through a callback, a pipe, a generator or a
//! list of queries that run at the same time.
use crate::typescript::rules::queries::chains::next_step;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::queries::order::uses::first_argument;
use crate::typescript::rules::security_values::{call_name, is_function_node, member_name, static_key, unwrapped};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::Node;

const THEN: &str = "then";
const OTHER_RESULTS: [&str; 12] = [THEN, "catch", "every", "filter", "finally", "find", "findIndex", "flatMap", "forEach", "map", "reduce", "some"];
const PASSING_STEPS: [&str; 12] = [
    "annotateLogs", "catchAll", "catchTag", "catchTags", "mapError", "orDie", "provide", "provideService", "retry", "tapError", "timeout", "withSpan",
];

/// `isWait`: `await` or `yield*`.
pub fn is_wait(node: Node) -> bool {
    node.is("AwaitExpression") || (node.is("YieldExpression") && node.flag("delegate"))
}

fn called_with(argument: Node) -> Option<Node> {
    argument.parent().filter(|call| call.is("CallExpression") && first_argument(*call) == Some(argument))
}

fn returning_callback(site: Node) -> Option<Node> {
    let parent = site.parent()?;
    let callback = if parent.is("ReturnStatement") { parent.ancestors().find(|ancestor| is_function_node(*ancestor))? } else { parent };
    Some(callback).filter(|callback| is_function_node(*callback))
}

/// `thenCall`: the `then` call that gives on what its callback returns.
pub fn then_call(site: Node) -> Option<Node> {
    let call = called_with(returning_callback(site)?)?;
    Some(call).filter(|call| call_name(*call).as_deref() == Some(THEN) && next_step(*call).is_none())
}

/// `carrierCall`: the call that runs a callback and gives on the rows it returns.
pub fn carrier_call(site: Node) -> Option<Node> {
    let callback = returning_callback(site)?;
    let tried = callback.parent().filter(|holder| holder.is("Property") && static_key(*holder).as_deref() == Some("try"));
    let argument = match tried {
        Some(holder) => holder.parent()?,
        None => callback,
    };
    called_with(argument).filter(|call| !call_name(*call).is_some_and(|name| OTHER_RESULTS.contains(&name.as_str())))
}

/// `calledName`.
pub fn called_name(node: Node) -> Option<String> {
    Some(node).filter(|node| node.is("CallExpression")).and_then(call_name)
}

/// `changingStep`: the first step of a pipe that can make something else of the rows.
fn changing_step(pipe: Node) -> Option<Node> {
    pipe.nodes("arguments").into_iter().find(|step| {
        let name = if step.is("MemberExpression") { member_name(*step) } else { called_name(*step) };
        !name.is_some_and(|name| PASSING_STEPS.contains(&name.as_str()))
    })
}

/// `isPassedOn`.
pub fn is_passed_on(pipe: Node) -> bool {
    changing_step(pipe).is_none() && next_step(pipe).is_none()
}

/// `mappingCallback`.
pub fn mapping_callback(pipe: Node) -> Option<Node> {
    changing_step(pipe).filter(|step| called_name(*step).as_deref() == Some("map")).and_then(first_argument)
}

/// `allCall`: `Promise.all([..])` or `Effect.all([..])`.
fn all_call(call: Node) -> Option<Node> {
    let callee = call.node("callee").filter(|_| call.is("CallExpression")).map(unwrapped).filter(|callee| callee.is("MemberExpression"))?;
    let owner = callee.node("object").map(unwrapped);
    let parallel = ["Promise", "Effect"].iter().any(|name| is_identifier(owner, name));
    Some(call).filter(|_| parallel && member_name(callee).as_deref() == Some("all"))
}

/// `parallelPattern`: the name that `const [a, b] = await Promise.all([...])` gives the query.
pub fn parallel_pattern(site: Node) -> Option<Node> {
    let list = site.parent().filter(|list| list.is("ArrayExpression"))?;
    let all = list.parent().and_then(all_call)?;
    let waited = carrier_call(all).unwrap_or(all).parent().filter(|waited| is_wait(*waited))?;
    let declarator = outer_of(waited).parent().filter(|declarator| declarator.is("VariableDeclarator"))?;
    let pattern = declarator.node("id").filter(|id| id.is("ArrayPattern"))?;
    let index = list.list("elements").iter().position(|element| *element == Some(site))?;
    pattern.list("elements").get(index).copied().flatten()
}
