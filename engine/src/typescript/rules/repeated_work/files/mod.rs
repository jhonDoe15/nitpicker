//! `no-stat-per-listed-entry`, `no-read-all-before-pass` and `input-reads.mts`: reads of whole inputs from the file
//! system.
pub mod filled;
pub mod listed;
pub mod read_all;
pub mod stat_per_entry;

use crate::typescript::rules::repeated_runs::{is_function, member_name};
use crate::typescript::rules::repeated_work::exits::pure_work::is_fs_read;
use crate::typescript::rules::repeated_work::{is_global, plain};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const READS: &[&str] = &["readFile", "readFileSync", "readJson", "readJsonSync"];

/// `isJsonParse`: `JSON.parse` of the global `JSON`.
pub fn is_json_parse(scopes: &Scopes, callee: Node) -> bool {
    let owner = callee
        .node("object")
        .filter(|_| callee.is("MemberExpression"))
        .map(plain);
    let global = owner.is_some_and(|owner| {
        owner.is("Identifier") && owner.name().as_deref() == Some("JSON") && is_global(scopes, owner)
    });
    global && member_name(callee).as_deref() == Some("parse")
}

/// `isInputRead`: a file read, maybe awaited or parsed as JSON.
pub fn is_input_read(scopes: &Scopes, node: Option<Node>) -> bool {
    let mut current = node;
    while let Some(item) = current {
        let value = plain(item);
        if value.is("AwaitExpression") {
            current = value.node("argument");
            continue;
        }
        if !value.is("CallExpression") {
            return false;
        }
        let Some(callee) = value.node("callee").map(plain) else {
            return false;
        };
        if is_json_parse(scopes, callee) {
            current = value.list("arguments").first().copied().flatten();
            continue;
        }
        let name = if callee.is("Identifier") {
            callee.name().map(Cow::into_owned)
        } else {
            member_name(callee)
        };
        return READS.contains(&name.unwrap_or_default().as_str()) && is_fs_read(scopes, callee);
    }
    false
}

/// `soleReturnedValue`: the body of an arrow function, or the argument of a body that only returns.
fn sole_returned_value(function: Node) -> Option<Node> {
    let body = function.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    let statements = body.nodes("body");
    let [only] = statements.as_slice() else { return None };
    only.node("argument").filter(|_| only.is("ReturnStatement"))
}

/// `readsPerElement`: a callback that returns a file read.
pub fn reads_per_element(scopes: &Scopes, function: Option<Node>) -> bool {
    function.is_some_and(|function| is_function(function) && is_input_read(scopes, sole_returned_value(function)))
}

/// `isLiteralList`.
pub fn is_literal_list(node: Node) -> bool {
    plain(node).is("ArrayExpression")
}
