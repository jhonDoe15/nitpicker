//! Whether every attempt sends the same request through the same client.
use super::File;
use super::built_clients::{
    PICKS_NEXT, RETRY_OPTIONS, called_name, is_empty_value, is_own_field, method_of, own_methods, resolve_function,
};
use super::failures::read_names::{is_defined_in, names_read_by};
use super::outer_retries::OuterRetry;
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::{member_name, static_key, unwrapped};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const MUTATORS: [&str; 9] = [
    "push", "unshift", "splice", "pop", "shift", "set", "delete", "append", "add",
];
const UPLOADS: [&str; 2] = ["Body", "file"];
const RETRY_VARIABLES: [&str; 2] = ["AWS_MAX_ATTEMPTS", "AWS_RETRY_MODE"];
static SWITCHES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)rotat|switch|fallback|exhaust|mark|disable|advance").expect("pattern"));
static STREAM_COMMAND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Stream(?:ing)?(?-u:\w)*Command$").expect("pattern"));
static STREAMS: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)createReadStream|readable").expect("pattern"));

fn is_pattern_target(node: Node) -> bool {
    node.ancestors().any(|parent| {
        let left = parent.node("left").filter(|_| parent.is("AssignmentExpression"));
        left.is_some_and(|left| (left.is("ArrayPattern") || left.is("ObjectPattern")) && left.contains(node))
    })
}

/// Whether a call belongs to the statement that ends the retry, such as a fallback after the last attempt.
fn is_last_step(call: Node) -> bool {
    let around = call.ancestors().take_while(|node| !is_function(*node));
    around
        .into_iter()
        .any(|node| node.is("ReturnStatement") || node.is("ThrowStatement"))
}

fn is_change(node: Node) -> bool {
    let mut target = node;
    let holder = |target: Node| {
        target
            .parent()
            .is_some_and(|parent| parent.is("MemberExpression") && parent.node("object") == Some(target))
    };
    while let Some(parent) = target.parent().filter(|_| holder(target)) {
        target = parent;
    }
    let Some(parent) = target.parent() else { return false };
    let called = target.is("MemberExpression") && parent.is("CallExpression") && parent.node("callee") == Some(target);
    let mutates = called && member_name(target).is_some_and(|name| MUTATORS.contains(&name.as_str()));
    let assigned = parent.is("AssignmentExpression")
        && parent.node("left") == Some(target)
        && !parent.node("right").is_some_and(is_empty_value);
    let deleted = parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("delete");
    mutates || is_pattern_target(target) || deleted || parent.is("UpdateExpression") || assigned
}

fn code_run_between<'v>(file: &File<'_, '_, 'v>, request: Node<'v>, whole: Node<'v>) -> Vec<Node<'v>> {
    let calls = whole
        .descendants()
        .into_iter()
        .filter(|node| node.is("CallExpression") && !request.contains(*node));
    let called = calls.flat_map(|call| {
        let found = call
            .node("callee")
            .and_then(|callee| resolve_function(file, unwrapped(callee)));
        found
            .filter(|found| is_function(*found))
            .map_or_else(|| method_of(call), |found| vec![found])
    });
    std::iter::once(whole)
        .chain(called.filter(|node| !node.contains(request)))
        .collect()
}

fn changes_own_field(values: &[Node], regions: &[Node]) -> bool {
    let nodes = regions.iter().flat_map(|region| region.descendants());
    let changed = nodes
        .filter(|node| node.is("ThisExpression") && is_change(*node))
        .filter_map(|node| node.parent());
    let fields: Vec<_> = changed
        .filter(|parent| parent.is("MemberExpression"))
        .filter_map(member_name)
        .collect();
    let is_changed = |node: Node| fields.iter().any(|name| is_own_field(node, name));
    !fields.is_empty()
        && values
            .iter()
            .any(|value| value.descendants().into_iter().any(is_changed))
}

/// The bodies of the functions, methods and getters a value runs, whose reads count as the value's own.
fn code_behind<'v>(file: &File<'_, '_, 'v>, value: Node<'v>) -> Vec<Node<'v>> {
    let behind = |node: Node<'v>| {
        if node.is("MemberExpression") {
            let own = node.node("object").is_some_and(|object| object.is("ThisExpression"));
            let owner = node.ancestors().find(|parent| parent.is("ClassBody")).filter(|_| own);
            return owner
                .zip(member_name(node))
                .map(|(owner, name)| own_methods(owner, &name))
                .unwrap_or_default();
        }
        let callee = node.node("callee").filter(|_| node.is("CallExpression"));
        let called = callee.and_then(|callee| resolve_function(file, unwrapped(callee)));
        called
            .filter(|called| is_function(*called))
            .and_then(|called| called.node("body"))
            .into_iter()
            .collect()
    };
    value.descendants().into_iter().flat_map(behind).collect()
}

fn changes_name<'v>(file: &File<'_, '_, 'v>, name: Node<'v>, params: &[Node<'v>], regions: &[Node<'v>]) -> bool {
    let Some(variable) = file.variable(name) else {
        return false;
    };
    params.iter().any(|param| is_defined_in(file, name, *param))
        || file
            .scopes
            .references(variable)
            .iter()
            .any(|each| is_change(each.identifier) && regions.iter().any(|region| region.contains(each.identifier)))
}

fn picks_another(node: Node) -> bool {
    node.is("CallExpression") && PICKS_NEXT.is_match(&called_name(node))
}

/// Whether a value may be a stream, which a client cannot send twice.
fn is_upload(node: Node) -> bool {
    (node.is("Property") && static_key(node).is_some_and(|key| UPLOADS.contains(&key.as_str())))
        || (node.is("CallExpression") && STREAMS.is_match(&called_name(node)))
}

pub fn sends_the_same_request<'v>(file: &File<'_, '_, 'v>, request: Node<'v>, outer: &OuterRetry<'v>) -> bool {
    let whole = outer.whole;
    let regions = code_run_between(file, request, whole);
    let mut seen = HashSet::from([request.index]);
    let mut read = vec![request];
    let mut at = 0;
    while at < read.len() {
        for name in names_read_by(read[at]) {
            if changes_name(file, name, &outer.params, &regions) {
                return false;
            }
            let Some(variable) = file.variable(name) else { continue };
            let declared = file.scopes.defs(variable).into_iter().map(|definition| definition.node);
            let inside = declared.filter(|node| node.is("VariableDeclarator") && whole.contains(*node));
            read.extend(
                inside
                    .filter_map(|node| node.node("init"))
                    .filter(|init| seen.insert(init.index)),
            );
        }
        let behind = code_behind(file, read[at]);
        read.extend(behind.into_iter().filter(|body| seen.insert(body.index)));
        at += 1;
    }
    let switches =
        |node: Node| node.is("CallExpression") && SWITCHES.is_match(&called_name(node)) && !is_last_step(node);
    let mut sent = read.iter().flat_map(|value| value.descendants());
    !(whole.descendants().into_iter().any(switches)
        || sent.any(|node| picks_another(node) || is_upload(node))
        || changes_own_field(&read, &regions))
}

fn is_streamed(node: Node) -> bool {
    let value = node
        .node("value")
        .filter(|_| node.is("Property") && static_key(node).as_deref() == Some("stream"));
    value.is_some_and(|value| value.get("value") != Value::Bool(false))
}

/// Whether the answer is streamed: a failure after its first part is one that no client repeats.
pub fn reads_stream<'v>(file: &File<'_, '_, 'v>, request: Node<'v>, attempt: Node<'v>) -> bool {
    let sent = request
        .nodes("arguments")
        .into_iter()
        .flat_map(|each| [each, resolve_constant(file.scopes, each)]);
    let command = |node: Node| {
        let callee = node.node("callee").filter(|_| node.is("NewExpression"));
        callee.is_some_and(|callee| STREAM_COMMAND.is_match(file.text(callee)))
    };
    sent.flat_map(|each| each.descendants()).any(is_streamed)
        || attempt.descendants().into_iter().any(|node| {
            command(node)
                || (node.is("ForOfStatement") && node.flag("await"))
                || (node.is("YieldExpression") && node.flag("delegate"))
        })
}

fn sets_retries(node: Node) -> bool {
    if node.is("Identifier") {
        return node.name().is_some_and(|name| RETRY_VARIABLES.contains(&name.as_ref()));
    }
    let left = node
        .node("left")
        .filter(|left| node.is("AssignmentExpression") && left.is("MemberExpression"));
    let other = left.filter(|left| !left.node("object").is_some_and(|object| object.is("ThisExpression")));
    other
        .and_then(member_name)
        .is_some_and(|name| RETRY_OPTIONS.contains(&name.as_str()))
}

pub fn sets_retries_later(program: Node) -> bool {
    program.descendants().into_iter().any(sets_retries)
}
