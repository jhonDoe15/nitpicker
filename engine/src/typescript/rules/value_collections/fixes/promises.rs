//! `promise-fixes.mts`: drop the `await` of a promise in `Promise.all([...])`, and await a single promise itself.
use super::{is_global_name, token_after};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::view::Node;

const UNARY_LEVEL: &[&str] = &[
    "Identifier",
    "CallExpression",
    "MemberExpression",
    "ChainExpression",
    "NewExpression",
    "ThisExpression",
];

fn has_transaction(text: &str) -> bool {
    text.to_lowercase().replace('\u{17F}', "s").contains("transaction")
}

/// `isTransactional`: a call whose callee mentions a transaction, or a node with such a decorator.
fn is_transactional(context: &Context, node: Node) -> bool {
    if node.is("CallExpression") {
        return node
            .node("callee")
            .is_some_and(|callee| has_transaction(text_of(context, callee)));
    }
    node.nodes("decorators")
        .into_iter()
        .any(|decorator| has_transaction(text_of(context, decorator)))
}

fn writes_anything(list: Node) -> bool {
    list.list("elements").into_iter().flatten().any(|element| {
        let mut pending = vec![element];
        while let Some(node) = pending.pop() {
            if node.is("AssignmentExpression") || node.is("UpdateExpression") {
                return true;
            }
            pending.extend(node.children());
        }
        false
    })
}

/// `mayRunTogether`: `Promise` is the global, no transaction holds the call and no promise writes anything.
pub fn may_run_together(context: &Context, call: Node) -> bool {
    let Some(list) = call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|list| list.is("ArrayExpression"))
    else {
        return false;
    };
    is_global_name(context, call, "Promise")
        && !call.ancestors().any(|ancestor| is_transactional(context, ancestor))
        && !writes_anything(list)
}

/// `dropAwaitFix`: removes the `await` keyword and the space after it.
pub fn drop_await_fix(context: &Context, element: Node) -> Option<Vec<Edit>> {
    let next = token_after(context, element.start() + "await".len() as u32)?;
    (!has_comment_in(context, element.start(), next)).then(|| vec![Edit::remove(element.start(), next)])
}

/// `awaitPromiseFix`: `await Promise.all([p]);` as a statement becomes `await p;`.
pub fn await_promise_fix(context: &Context, call: Node, only: Node) -> Option<Vec<Edit>> {
    let awaited = call
        .parent()
        .filter(|awaited| awaited.is("AwaitExpression") && awaited.node("argument") == Some(call))?;
    if !awaited
        .parent()
        .is_some_and(|statement| statement.is("ExpressionStatement"))
        || !is_global_name(context, call, "Promise")
        || has_comment_in(context, call.start(), call.end())
    {
        return None;
    }
    let text = text_of(context, only);
    let text = if UNARY_LEVEL.contains(&only.kind()) {
        text.to_string()
    } else {
        format!("({text})")
    };
    Some(vec![Edit::replace(call.start(), call.end(), text)])
}
