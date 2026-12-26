//! The calls between two attempts that change nothing the retry depends on: logging, waiting and counting.
use crate::typescript::rules::client_retries::File;
use crate::typescript::rules::client_retries::built_clients::{
    called_name, is_empty_value, method_of, resolve_function,
};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::writes::retry_loops::descendants;
use crate::typescript::rules::writes::syntax::unwrapped;
use regex::Regex;
use std::sync::LazyLock;

const PLAIN: &str = "(?i)^on[A-Z]|^(?:error|info|set(?:Timeout|Attribute))$|log|warn|debug|trace|report|track|record\
    |print|sleep|delay|wait|pause|back_?off|metric|increment|capture|emit|notify|write";
static PLAIN_STEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(PLAIN).expect("pattern"));
static DECIDES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)throw|assert|abort|fail|exit|check|ensure|switch|rotat|fallback|mark").expect("pattern")
});

fn is_plain_name(call: Node) -> bool {
    let name = called_name(call);
    PLAIN_STEP.is_match(&name) && !DECIDES.is_match(&name)
}

fn acts(node: Node) -> bool {
    node.is("ThrowStatement") || (node.is("AssignmentExpression") && !node.node("right").is_some_and(is_empty_value))
}

fn is_plain_call<'v>(file: &File<'_, '_, 'v>, call: Node<'v>) -> bool {
    let found = call
        .node("callee")
        .and_then(|callee| resolve_function(file, unwrapped(callee)));
    let body = match found.filter(|found| is_function(*found)) {
        Some(found) => found.node("body"),
        None => method_of(call).first().copied(),
    };
    let Some(body) = body else { return is_plain_name(call) };
    let nodes = descendants(body);
    let mut calls = nodes.iter().filter(|node| node.is("CallExpression"));
    !nodes.iter().any(|node| acts(*node)) && (is_plain_name(call) || calls.all(|each| is_plain_name(*each)))
}

fn is_step(node: Node) -> bool {
    let Some(mut expression) = node.node("expression").filter(|_| node.is("ExpressionStatement")) else {
        return false;
    };
    let waits = |node: Node| {
        node.is("AwaitExpression") || (node.is("UnaryExpression") && node.text("operator").as_deref() == Some("void"))
    };
    while let Some(inner) = expression.node("argument").filter(|_| waits(expression)) {
        expression = inner;
    }
    matches!(
        unwrapped(expression).kind(),
        "CallExpression" | "LogicalExpression" | "ConditionalExpression"
    )
}

pub fn runs_plain_calls<'v>(file: &File<'_, '_, 'v>, step: Node<'v>) -> bool {
    let calls = descendants(step).into_iter().filter(|node| node.is("CallExpression"));
    let outermost = calls.filter(|call| {
        !call
            .ancestors()
            .any(|node| node.is("CallExpression") && step.contains(node))
    });
    outermost.into_iter().all(|call| is_plain_call(file, call))
}

pub fn has_plain_steps<'v>(file: &File<'_, '_, 'v>, node: Node<'v>) -> bool {
    descendants(node)
        .into_iter()
        .filter(|each| is_step(*each))
        .all(|step| runs_plain_calls(file, step))
}
