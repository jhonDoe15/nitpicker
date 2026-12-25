//! `guards/unchanged-lists.mts`: whether a list may have changed since a place in the code.

use crate::typescript::rules::repeated_runs::{is_function, member_name};
use crate::typescript::rules::support::nodes::callee_name;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

const READING_STEPS: &str = "at concat entries every filter find findIndex flatMap forEach includes indexOf join keys map \
                             reduce slice some toReversed toSorted values";
const WRAPPERS: &[&str] = &["TSAsExpression", "TSNonNullExpression", "TSSatisfiesExpression"];

fn written(member: Node) -> bool {
    member.parent().is_some_and(|user| {
        let assigned = user.is("AssignmentExpression") && user.node("left") == Some(member);
        assigned
            || user.is("UpdateExpression")
            || user.is("UnaryExpression") && user.text("operator").as_deref() == Some("delete")
    })
}

fn reads_member(member: Node) -> bool {
    if written(member) {
        return false;
    }
    let by_key = member
        .node("property")
        .is_some_and(|property| property.is("Literal") && matches!(property.get("value"), Value::Text(..)));
    if member.flag("computed") && !by_key {
        return true;
    }
    let name = member_name(member).unwrap_or_default();
    let called = member
        .parent()
        .is_some_and(|user| user.is("CallExpression") && user.node("callee") == Some(member));
    if called {
        READING_STEPS.split_whitespace().any(|step| step == name)
    } else {
        name == "length"
    }
}

pub fn only_reads(node: Node) -> bool {
    let Some(user) = node.parent() else { return false };
    match user.kind() {
        "MemberExpression" => user.node("object") == Some(node) && reads_member(user),
        "CallExpression" => user.node("callee").and_then(callee_name).as_deref() == Some("zip"),
        "ForOfStatement" => user.node("right") == Some(node),
        "ReturnStatement" | "SpreadElement" => true,
        kind => WRAPPERS.contains(&kind) && only_reads(user),
    }
}

fn function_around(node: Node) -> Option<Node> {
    std::iter::successors(node.parent(), |at| at.parent()).find(|at| is_function(*at))
}

/// `mayChange`: whether a use of either list, after the check or in another function, does more than read it.
pub fn may_change(scopes: &Scopes, lists: [SymbolId; 2], check: Node) -> bool {
    let home = function_around(check);
    lists.iter().flat_map(|list| scopes.references(*list)).any(|reference| {
        let identifier = reference.identifier;
        let elsewhere = identifier.start() >= check.end() || function_around(identifier) != home;
        elsewhere && (reference.write || !only_reads(identifier))
    })
}
