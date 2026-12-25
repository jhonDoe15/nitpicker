//! `promiseSteps` of `promise-methods.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{called_member, member_name, unwrapped};
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::fixes::promises::{
    await_promise_fix, drop_await_fix, may_run_together,
};
use crate::typescript::rules::value_collections::fixes::suggesting;

const PROMISE_METHODS: &[&str] = &["all", "allSettled", "any", "race"];

fn promise_method(call: Node) -> Option<String> {
    let member = called_member(call)?;
    let owner = unwrapped(member.node("object")?);
    let method = member_name(member)?;
    (owner.is("Identifier") && owner.name().as_deref() == Some("Promise") && PROMISE_METHODS.contains(&method.as_str()))
        .then_some(method)
}

pub fn steps<'v>(context: &Context, call: Node<'v>) -> Vec<(Node<'v>, String, Fixes)> {
    let Some(method) = promise_method(call) else {
        return Vec::new();
    };
    let arguments = call.nodes("arguments");
    let Some(list) = arguments
        .first()
        .filter(|list| arguments.len() == 1 && list.is("ArrayExpression"))
    else {
        return Vec::new();
    };
    let elements = list.list("elements");
    let awaited: Vec<Node> = elements
        .iter()
        .flatten()
        .copied()
        .filter(|element| element.is("AwaitExpression"))
        .collect();
    if !awaited.is_empty() {
        let message = format!(
            "This `await` waits for its promise before `Promise.{method}` sees it, so the promises no longer run together. Pass the promise without `await`."
        );
        let together = method == "all" && may_run_together(context, call);
        let offered = |node: Node| suggesting("dropAwait", if together { drop_await_fix(context, node) } else { None });
        return awaited
            .into_iter()
            .map(|node| (node, message.clone(), offered(node)))
            .collect();
    }
    let advice = match method.as_str() {
        "all" => "Await the promise itself where the array result is not used.",
        "race" => "Use the promise itself: `await promise`.",
        _ => return Vec::new(),
    };
    match elements.as_slice() {
        [Some(only)] if !only.is("SpreadElement") => {
            let message = format!("`Promise.{method}` over one promise only waits for that promise. {advice}");
            vec![(
                call,
                message,
                suggesting("awaitPromise", await_promise_fix(context, call, *only)),
            )]
        }
        _ => Vec::new(),
    }
}
