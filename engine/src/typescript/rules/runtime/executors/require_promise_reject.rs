//! `require-promise-reject`: a `new Promise` executor that waits on events, streams or callbacks and never rejects.
//! Ported from `require-promise-reject.mts`, without the type checker.
use super::callbacks::{ignored_errors, reads_error, Finding};
use super::nodes::is_function_expression;
use super::sources::{promise_executor, Kind, PromiseExecutor, Source};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::forget_references;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::Context;
use std::collections::HashSet;

const RULE: &str = "require-promise-reject";
const ALLOWED: &str = "`new Promise((resolve, reject) => { source.once('error', reject); ... })`, or a form that rejects by itself: `once` from `node:events`, `pipeline` or `finished` from `node:stream/promises`, or `util.promisify`.";

fn missing_reject(source: &str) -> String {
    format!("This promise settles only from {source}, but its executor never rejects, so when that event source or callback fails the promise stays pending and its caller waits forever. Take `reject` and wire the failure to it: {ALLOWED}")
}

fn is_guarded(env: Env, receivers: &HashSet<&str>, source: &Source) -> bool {
    if source.kind != Kind::Callback {
        return source.kind == Kind::Listener(Some("error".to_string())) || receivers.contains(source.receiver.as_str());
    }
    let callbacks: Vec<Node> = source.call.nodes("arguments").into_iter().filter(|argument| is_function_expression(Some(*argument))).collect();
    !callbacks.is_empty() && callbacks.into_iter().all(|callback| reads_error(env, callback))
}

fn report_missing(context: &mut Context, env: Env, found: &PromiseExecutor) {
    let receivers: HashSet<&str> = found.sources.iter().filter(|source| source.kind == Kind::Listener(Some("error".to_string()))).map(|source| source.receiver.as_str()).collect();
    let Some(source) = found.sources.iter().find(|source| !is_guarded(env, &receivers, source)) else { return };
    let parameters = found.executor.nodes("params");
    let node = parameters.get(1).or(parameters.first()).copied().unwrap_or(found.executor);
    context.report_range(RULE, node.start(), Some(node.end()), missing_reject(&source.text));
}

fn fill(finding: &Finding) -> String {
    finding.message.replace("{{name}}", &finding.name).replace("{{callee}}", &finding.callee)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    forget_references();
    let env = Env { scopes, source: context.file.text };
    for construction in view.nodes().filter(|node| node.is("NewExpression")) {
        let Some(found) = promise_executor(env, construction) else { continue };
        if !found.rejects {
            report_missing(context, env, &found);
            continue;
        }
        for finding in ignored_errors(env, &found, &found.resolve) {
            context.report_range(RULE, finding.node.start(), Some(finding.node.end()), fill(&finding));
        }
    }
}
