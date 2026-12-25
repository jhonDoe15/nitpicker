//! `require-promise-reject`: a `new Promise` executor that waits on events, streams or callbacks and never rejects.
//! Ported from `require-promise-reject.mts`, without the type checker.
use super::callbacks::{Finding, ignored_errors, reads_error};
use super::nodes::{is_function_expression, nodes_inside};
use super::sources::child_close::is_started_process;
use super::sources::{Kind, PromiseExecutor, Source, is_listener_call, promise_executor};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::forget_references;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const RULE: &str = "require-promise-reject";
const ALLOWED: &str = "`new Promise((resolve, reject) => { source.once('error', reject); ... })`, or a form that rejects by itself: `once` from `node:events`, `pipeline` or `finished` from `node:stream/promises`, or `util.promisify`.";

fn missing_reject(source: &str) -> String {
    format!(
        "This promise settles only from {source}, but its executor never rejects, so when that event source or callback fails the promise stays pending and its caller waits forever. Take `reject` and wire the failure to it: {ALLOWED}"
    )
}

fn error_listeners<'v>(env: Env<'_, '_, 'v>, found: &PromiseExecutor<'v>) -> HashSet<String> {
    let Some(body) = found.executor.node("body") else {
        return HashSet::new();
    };
    nodes_inside(body, false)
        .into_iter()
        .filter(|call| is_listener_call(*call))
        .filter(|call| {
            call.nodes("arguments")
                .first()
                .is_some_and(|event| event.is("Literal") && event.text("value").as_deref() == Some("error"))
        })
        .filter_map(|call| call.node("callee")?.node("object"))
        .map(|object| env.text(object).to_string())
        .collect()
}

fn closes_a_process<'v>(env: Env<'_, '_, 'v>, closing: &HashSet<String>, source: &Source<'v>) -> bool {
    source.kind == Kind::Listener(Some("close".to_string()))
        && closing.contains(source.receiver.as_str())
        && source
            .call
            .node("callee")
            .and_then(|callee| callee.node("object"))
            .is_some_and(|object| is_started_process(env, object))
}

fn is_guarded<'v>(
    env: Env<'_, '_, 'v>,
    receivers: &HashSet<&str>,
    closing: &HashSet<String>,
    source: &Source<'v>,
) -> bool {
    if source.kind != Kind::Callback {
        return source.kind == Kind::Listener(Some("error".to_string()))
            || receivers.contains(source.receiver.as_str())
            || closes_a_process(env, closing, source);
    }
    let callbacks: Vec<Node> = source
        .call
        .nodes("arguments")
        .into_iter()
        .filter(|argument| is_function_expression(Some(*argument)))
        .collect();
    !callbacks.is_empty() && callbacks.into_iter().all(|callback| reads_error(env, callback))
}

fn report_missing<'v>(context: &mut Context, env: Env<'_, '_, 'v>, found: &PromiseExecutor<'v>) {
    let receivers: HashSet<&str> = found
        .sources
        .iter()
        .filter(|source| source.kind == Kind::Listener(Some("error".to_string())))
        .map(|source| source.receiver.as_str())
        .collect();
    let closing = error_listeners(env, found);
    let Some(source) = found
        .sources
        .iter()
        .find(|source| !is_guarded(env, &receivers, &closing, source))
    else {
        return;
    };
    let parameters = found.executor.nodes("params");
    let node = parameters
        .get(1)
        .or(parameters.first())
        .copied()
        .unwrap_or(found.executor);
    context.report_range(RULE, node.start(), Some(node.end()), missing_reject(&source.text));
}

fn fill(finding: &Finding) -> String {
    finding
        .message
        .replace("{{name}}", &finding.name)
        .replace("{{callee}}", &finding.callee)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    forget_references();
    let env = Env {
        scopes,
        source: context.file.text,
    };
    for construction in view.nodes().filter(|node| node.is("NewExpression")) {
        let Some(found) = promise_executor(env, construction) else {
            continue;
        };
        if !found.rejects {
            report_missing(context, env, &found);
            continue;
        }
        for finding in ignored_errors(env, &found, &found.resolve) {
            context.report_range(RULE, finding.node.start(), Some(finding.node.end()), fill(&finding));
        }
    }
}
