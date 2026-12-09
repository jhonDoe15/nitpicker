//! `promiseSteps` of `promise-methods.mts`.
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::support::view::Node;

const PROMISE_METHODS: &[&str] = &["all", "allSettled", "any", "race"];

fn promise_method(call: Node) -> Option<String> {
    let member = called_member(call)?;
    let owner = unwrapped(member.node("object")?);
    let method = member_name(member)?;
    (owner.is("Identifier") && owner.name().as_deref() == Some("Promise") && PROMISE_METHODS.contains(&method.as_str())).then_some(method)
}

pub fn steps<'v>(call: Node<'v>) -> Vec<(Node<'v>, String)> {
    let Some(method) = promise_method(call) else { return Vec::new() };
    let arguments = call.nodes("arguments");
    let Some(list) = arguments.first().filter(|list| arguments.len() == 1 && list.is("ArrayExpression")) else { return Vec::new() };
    let elements = list.list("elements");
    let awaited: Vec<Node> = elements.iter().flatten().copied().filter(|element| element.is("AwaitExpression")).collect();
    if !awaited.is_empty() {
        let message = format!("This `await` waits for its promise before `Promise.{method}` sees it, so the promises no longer run together. Pass the promise without `await`.");
        return awaited.into_iter().map(|node| (node, message.clone())).collect();
    }
    let advice = match method.as_str() {
        "all" => "Await the promise itself where the array result is not used.",
        "race" => "Use the promise itself: `await promise`.",
        _ => return Vec::new(),
    };
    match elements.as_slice() {
        [Some(only)] if !only.is("SpreadElement") => vec![(call, format!("`Promise.{method}` over one promise only waits for that promise. {advice}"))],
        _ => Vec::new(),
    }
}
