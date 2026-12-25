//! Whether an attempt does nothing that can fail except send its request.
use super::built_clients::called_name;
use super::outer_retries::OuterRetry;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::syntax::{member_name, unwrapped};

const PLAIN_CALLS: [&str; 23] = [
    "log",
    "info",
    "warn",
    "error",
    "debug",
    "trace",
    "at",
    "filter",
    "find",
    "flatMap",
    "includes",
    "join",
    "map",
    "now",
    "push",
    "replace",
    "slice",
    "sort",
    "split",
    "startsWith",
    "toISOString",
    "toString",
    "trim",
];
const TAKES_CODE: [&str; 5] = ["filter", "find", "flatMap", "map", "sort"];
const CONVERSIONS: [&str; 3] = ["Boolean", "Number", "String"];
const OWN_WORK: [&str; 5] = [
    "ThrowStatement",
    "ForOfStatement",
    "ContinueStatement",
    "ImportExpression",
    "TaggedTemplateExpression",
];

/// Whether an argument hides no code: a function passed by name may fail on the answer it reads.
fn is_visible(argument: Node) -> bool {
    argument.is("Identifier") && argument.name().is_some_and(|name| CONVERSIONS.contains(&name.as_ref()))
        || !(argument.is("Identifier") || argument.is("MemberExpression"))
}

fn is_plain_build(name: &str, node: Node) -> bool {
    name == "Map" || name == "Set" || (name == "Date" && node.nodes("arguments").is_empty())
}

fn is_own_work(node: Node) -> bool {
    let callee = node.node("callee");
    match node.kind() {
        "CallExpression" => {
            let member = callee.map(unwrapped).filter(|callee| callee.is("MemberExpression"));
            let visible =
                |name: &str| !TAKES_CODE.contains(&name) || node.nodes("arguments").into_iter().all(is_visible);
            !member
                .and_then(member_name)
                .is_some_and(|name| PLAIN_CALLS.contains(&name.as_str()) && visible(&name))
        }
        "NewExpression" => {
            let name = callee
                .filter(|callee| callee.is("Identifier"))
                .and_then(|callee| callee.name());
            !name.is_some_and(|name| is_plain_build(&name, node))
        }
        kind => OWN_WORK.contains(&kind),
    }
}

fn waits_for_more(request: Node, node: Node) -> bool {
    if node.is("AwaitExpression") {
        return !node.node("argument").is_some_and(|argument| argument.contains(request));
    }
    node.is("CallExpression") && called_name(node) == "timeout" && request.contains(node)
}

fn identifier_text(node: Option<Node>) -> Option<String> {
    node.filter(|node| node.is("Identifier"))
        .and_then(|node| node.name())
        .map(|name| name.into_owned())
}

fn is_command_of(request: Node, node: Node) -> bool {
    let built = node.is("NewExpression") && node.node("callee").is_some_and(|callee| callee.is("Identifier"));
    let holder = node.parent().filter(|parent| built && parent.is("VariableDeclarator"));
    let name = holder.and_then(|holder| identifier_text(holder.node("id")));
    name.is_some() && name == identifier_text(request.nodes("arguments").first().copied())
}

fn leaves_on_success(attempt: Node) -> bool {
    if !attempt.is("BlockStatement") || !attempt.parent().is_some_and(|parent| parent.is("TryStatement")) {
        return true;
    }
    attempt
        .nodes("body")
        .last()
        .is_some_and(|last| last.is("ReturnStatement") || last.is("BreakStatement"))
}

pub fn does_only_request(request: Node, outer: &OuterRetry) -> bool {
    let handlers: Vec<_> = outer
        .whole
        .descendants()
        .into_iter()
        .filter(|node| node.is("CatchClause"))
        .collect();
    let own = |node: &Node| {
        (waits_for_more(request, *node) || (is_own_work(*node) && !request.contains(*node)))
            && !is_command_of(request, *node)
            && !handlers.iter().any(|handler| handler.contains(*node))
    };
    leaves_on_success(outer.attempt) && !outer.attempt.descendants().iter().any(own)
}
