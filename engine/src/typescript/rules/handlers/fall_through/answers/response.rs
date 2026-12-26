//! Answers on a response: `res.json(..)`, also behind `status(..)` and the other calls that give the response back.
use super::super::conditions::{bare, plain_text};
use super::super::{File, enclosing_statement};
use super::continuation::names_error;
use super::{Weight, call_of};
use crate::typescript::rules::handlers::walk::{chain_of, named_member};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const SENDERS: [&str; 8] = [
    "send",
    "json",
    "end",
    "redirect",
    "sendStatus",
    "sendFile",
    "jsonp",
    "render",
];
const MORE_SENDERS: [&str; 2] = ["download", "sendfile"];
const CHAINED: [&str; 11] = [
    "status",
    "code",
    "set",
    "header",
    "type",
    "contentType",
    "cookie",
    "writeHead",
    "setHeader",
    "append",
    "clearCookie",
];
const WITH_STATUS: [&str; 4] = ["status", "code", "writeHead", "sendStatus"];
const SUCCESSES: [&str; 6] = [
    "OK",
    "CREATED",
    "ACCEPTED",
    "NO_CONTENT",
    "RESET_CONTENT",
    "PARTIAL_CONTENT",
];

fn method(call: Node) -> Option<String> {
    call.node("callee")
        .filter(|_| call.is("CallExpression"))
        .and_then(named_member)
}

fn chained_object(link: Node) -> Option<Node> {
    method(link).filter(|name| CHAINED.contains(&name.as_str()))?;
    link.node("callee")?.node("object").map(bare)
}

/// The response a call sends; `wide` also counts a download.
pub fn sent_by<'s>(file: &File<'_, '_, 's>, call: Node<'s>, wide: bool) -> Option<Node<'s>> {
    let name = method(call)?;
    if !SENDERS.contains(&name.as_str()) && !(wide && MORE_SENDERS.contains(&name.as_str())) {
        return None;
    }
    let object = call.node("callee")?.node("object").map(bare);
    chain_of(object, chained_object)
        .last()
        .copied()
        .filter(|root| file.is_response(*root))
}

/// `res.end()` with nothing in it only closes the answer.
pub fn only_closes<'s>(file: &File<'_, '_, 's>, call: Node<'s>) -> bool {
    method(call).as_deref() == Some("end")
        && call.nodes("arguments").is_empty()
        && call
            .node("callee")
            .and_then(|callee| callee.node("object"))
            .is_some_and(|object| file.is_response(bare(object)))
}

/// `deferred.reject(..)`: the answer of a function that gives a promise to the callers without a callback.
pub fn settles_deferred(call: Node) -> bool {
    let object = call.node("callee").and_then(|callee| callee.node("object")).map(bare);
    let name = object.and_then(|object| named_member(object).or(object.name().map(Cow::into_owned)));
    matches!(method(call).as_deref(), Some("resolve" | "reject"))
        && name.is_some_and(|name| {
            let name = name.to_ascii_lowercase();
            name.ends_with("deferred") || name.ends_with("defer")
        })
}

/// `res.destroy()` ends the response without an answer.
pub fn breaks_off<'s>(file: &File<'_, '_, 's>, call: Node<'s>) -> bool {
    method(call).as_deref() == Some("destroy")
        && call
            .node("callee")
            .and_then(|callee| callee.node("object"))
            .is_some_and(|object| file.is_response(bare(object)))
}

const BEGINNINGS: [&str; 3] = ["writeHead", "write", "flushHeaders"];

/// Whether the expression works on the response itself: `res.status(500)`, `res.write(..)`.
pub fn prepares<'s>(file: &File<'_, '_, 's>, expression: Node<'s>) -> bool {
    let object = call_of(expression).and_then(|call| call.node("callee")?.node("object").map(bare));
    chain_of(object, chained_object)
        .last()
        .is_some_and(|root| file.is_response(*root))
}

/// Whether the expression sends the first part of the response: `res.writeHead(..)`, `res.write(..)`.
pub fn begins<'s>(file: &File<'_, '_, 's>, expression: Node<'s>) -> bool {
    let name = call_of(expression).and_then(method);
    name.is_some_and(|name| BEGINNINGS.contains(&name.as_str())) && prepares(file, expression)
}

fn status_weight(file: &File, status: Node) -> Weight {
    let shown = plain_text(file.text, bare(status));
    if status.is("Literal") {
        return if shown.starts_with('2') {
            Weight::Success
        } else {
            Weight::Refusal
        };
    }
    let Some((object, name)) = shown.rsplit_once('.') else {
        return Weight::Plain;
    };
    if !object.to_ascii_lowercase().contains("status") {
        return Weight::Plain;
    }
    if SUCCESSES.contains(&name) {
        Weight::Success
    } else {
        Weight::Refusal
    }
}

/// The status given in a chain of calls on the response.
fn chain_status(call: Node<'_>) -> Option<Node<'_>> {
    let links = chain_of(Some(call), |link| {
        let is_sender = method(link).is_some_and(|name| SENDERS.contains(&name.as_str()));
        if is_sender {
            link.node("callee")?.node("object").map(bare)
        } else {
            chained_object(link)
        }
    });
    links.into_iter().find_map(|link| {
        method(link).filter(|name| WITH_STATUS.contains(&name.as_str()))?;
        link.nodes("arguments").first().copied()
    })
}

/// The status an earlier statement sets: `res.status(202);`, `res.writeHead(202);`, `res.statusCode = 202;`.
fn set_status<'s>(file: &File<'_, '_, 's>, statement: Node<'s>, name: &str) -> Option<Node<'s>> {
    let expression = statement
        .node("expression")
        .filter(|_| statement.is("ExpressionStatement"))?;
    let is_same = |node: Node<'s>| node.name().as_deref() == Some(name) && file.is_response(node);
    if expression.is("AssignmentExpression") {
        let left = expression
            .node("left")
            .filter(|left| named_member(*left).as_deref() == Some("statusCode"))?;
        return left
            .node("object")
            .filter(|object| is_same(*object))
            .and_then(|_| expression.node("right"));
    }
    let call = call_of(expression)?;
    let root = chain_of(Some(call), chained_object).last().copied()?;
    is_same(root).then(|| chain_status(call)).flatten()
}

pub fn weight<'s>(file: &File<'_, '_, 's>, call: Node<'s>, name: &str) -> Weight {
    let earlier = || {
        let statement = enclosing_statement(call)?;
        let block = statement.parent().filter(|parent| parent.is("BlockStatement"))?;
        let before = block
            .nodes("body")
            .into_iter()
            .take_while(|sibling| *sibling != statement);
        before.filter_map(|sibling| set_status(file, sibling, name)).last()
    };
    if call
        .nodes("arguments")
        .first()
        .is_some_and(|sent| names_error(file, bare(*sent)))
    {
        return Weight::Refusal;
    }
    chain_status(call)
        .or_else(earlier)
        .map_or(Weight::Plain, |status| status_weight(file, status))
}
