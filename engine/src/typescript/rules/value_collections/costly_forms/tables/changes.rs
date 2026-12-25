//! `tables/changes.mts`: whether anything may add to a list, take from it or order it anew, under any of its names.
use super::super::lookup::read_only::is_assignment_target;
use super::super::lookup::written::growth::handed_on::names_given;
use super::super::lookup::written::growth::is_changed_through_names;
use super::super::runs::method_call_on;
use crate::typescript::rules::repeated_runs::{member_name, outer_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

/// The methods that are known to leave a list, a map or a text as it is.
const READING: &[&str] = &[
    "at",
    "charAt",
    "concat",
    "endsWith",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "format",
    "get",
    "getTime",
    "has",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "localeCompare",
    "map",
    "match",
    "matchAll",
    "padEnd",
    "padStart",
    "reduce",
    "reduceRight",
    "replace",
    "replaceAll",
    "slice",
    "some",
    "split",
    "startsWith",
    "substring",
    "test",
    "toLowerCase",
    "toReversed",
    "toSorted",
    "toSpliced",
    "toString",
    "toUpperCase",
    "trim",
    "trimEnd",
    "trimStart",
    "valueOf",
    "values",
    "with",
];
const WRITING: &[&str] = &["assign", "defineProperty"];

fn is_statement(call: Node) -> bool {
    outer_of(call).parent().is_some_and(|parent| {
        parent.is("ExpressionStatement") || (parent.is("AwaitExpression") && is_statement(parent))
    })
}

fn writes_first(callee: Node) -> bool {
    let object = callee
        .node("object")
        .filter(|object| object.is("Identifier"))
        .and_then(|object| object.name());
    object.as_deref() == Some("Object")
        && !callee.flag("computed")
        && member_name(callee).is_some_and(|name| WRITING.contains(&name.as_str()))
}

/// Whether the part is given to code that may write to it: a function of another file that is called for its effect.
fn is_handed_over<'v>(scopes: &Scopes<'_, 'v>, part: Node<'v>) -> bool {
    let outer = outer_of(part);
    let Some(call) = outer.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let Some(callee) = call.node("callee").filter(|callee| *callee != outer) else {
        return false;
    };
    if writes_first(callee) {
        return call.nodes("arguments").first() == Some(&outer);
    }
    callee.is("Identifier") && is_statement(call) && names_given(scopes, outer).is_empty()
}

fn changes<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    match method_call_on(node) {
        Some(used) if used.call.is_some() => !used.name.is_some_and(|name| READING.contains(&name.as_str())),
        Some(used) => is_assignment_target(node) || used.member.is_some_and(is_assignment_target),
        None => is_assignment_target(node) || is_handed_over(scopes, node),
    }
}

/// `changesWithin`: looks at the uses of the name in the given code, and at every use of the names it is handed on to.
pub fn changes_within<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>, code: Option<Node<'v>>) -> bool {
    variable_of(scopes, name)
        .is_some_and(|start| is_changed_through_names(scopes, start, code, |part| changes(scopes, part)))
}
