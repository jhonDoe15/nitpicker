//! `filled-lists.mts`: a list filled with every input read, by a mapped read or by a loop that pushes reads.
use super::{is_input_read, is_literal_list, reads_per_element};
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

fn mapped_reads(scopes: &Scopes, node: Node) -> bool {
    let call = plain(node);
    let Some(callee) = call.node("callee").filter(|_| call.is("CallExpression")).map(plain) else {
        return false;
    };
    callee.is("MemberExpression")
        && member_name(callee).as_deref() == Some("map")
        && callee.node("object").is_some_and(|object| !is_literal_list(object))
        && reads_per_element(scopes, call.list("arguments").first().copied().flatten())
}

fn promise_all(node: Node) -> Option<Option<Node>> {
    let value = plain(node);
    let call = value
        .node("argument")
        .filter(|_| value.is("AwaitExpression"))
        .map(plain)
        .filter(|call| call.is("CallExpression"))?;
    let callee = plain(call.node("callee")?);
    let owner = callee
        .node("object")
        .filter(|_| callee.is("MemberExpression"))
        .map(plain)?;
    let all = owner.is("Identifier")
        && owner.name().as_deref() == Some("Promise")
        && member_name(callee).as_deref() == Some("all");
    all.then(|| call.list("arguments").first().copied().flatten())
}

/// `readAllInit`: an initializer that reads every input, maybe in `await Promise.all(...)`.
pub fn read_all_init(scopes: &Scopes, init: Node) -> bool {
    match promise_all(init) {
        Some(all) => all.is_some_and(|all| mapped_reads(scopes, all)),
        None => mapped_reads(scopes, init),
    }
}

/// `pushLoopFiller`: the next statement is a loop that only pushes a read into the list.
pub fn push_loop_filler<'s>(scopes: &Scopes<'_, 's>, statement: Option<Node<'s>>, name: &str) -> Option<Node<'s>> {
    let statement = statement.filter(|statement| statement.is("ForOfStatement"))?;
    if statement.node("right").is_none_or(is_literal_list) {
        return None;
    }
    let body = statement.node("body")?;
    let only = if body.is("BlockStatement") && body.nodes("body").len() == 1 {
        body.list("body")[0]
    } else {
        Some(body)
    };
    let call = only
        .filter(|only| only.is("ExpressionStatement"))
        .and_then(|only| only.node("expression"))
        .map(plain)?;
    let arguments = call.list("arguments");
    if !call.is("CallExpression") || arguments.len() != 1 {
        return None;
    }
    let callee = plain(call.node("callee")?);
    let target = callee
        .node("object")
        .filter(|_| callee.is("MemberExpression"))
        .map(plain)?;
    let pushes = target.is("Identifier")
        && target.name().as_deref() == Some(name)
        && member_name(callee).as_deref() == Some("push");
    (pushes && is_input_read(scopes, arguments[0])).then_some(statement)
}
