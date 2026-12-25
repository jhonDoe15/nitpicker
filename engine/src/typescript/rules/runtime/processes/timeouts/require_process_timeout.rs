//! `require-process-timeout`: a process that production code waits for, started without a deadline. Ported from
//! `require-process-timeout.mts`.
use super::completion::{is_awaited, waits_for_child_end};
use super::deadline::{lacks_deadline, options_argument};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::bindings::{subprocess_bindings, with_promisified};
use crate::typescript::rules::runtime::processes::callees::{
    callee_method, display_name, promisified_binding, template_tag,
};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, module_bindings};

const RULE: &str = "require-process-timeout";
const EVENTS: [&str; 2] = ["events", "node:events"];
const COMMAND_ONLY: [&str; 4] = ["execSync", "exec", "execaCommand", "execaCommandSync"];
const SYNC_CALLS: [&str; 6] = [
    "execSync",
    "execFileSync",
    "spawnSync",
    "execaSync",
    "execaCommandSync",
    "$sync",
];
const BUFFERED_CALLS: [&str; 2] = ["exec", "execFile"];
const EXECA_CALLS: [&str; 4] = ["execa", "execaCommand", "execaNode", "$"];
const STREAM_CALLS: [&str; 2] = ["spawn", "fork"];
const NODE_SIGNALS: [&str; 1] = ["signal"];
const EXECA_SIGNALS: [&str; 2] = ["cancelSignal", "signal"];
const TAIL: &str = "This code waits for the child process to exit, so a command that never exits hangs this request, job or command for good. An exception fits only a program whose purpose is to run the child to completion, such as a build wrapper.";

fn waits<'v>(env: Env<'_, '_, 'v>, node: Node<'v>, name: &str, events: &ModuleBindings) -> bool {
    if SYNC_CALLS.contains(&name) || BUFFERED_CALLS.contains(&name) {
        return true;
    }
    if EXECA_CALLS.contains(&name) {
        return is_awaited(env, node);
    }
    STREAM_CALLS.contains(&name) && waits_for_child_end(env, node, events)
}

fn signal_keys(name: &str) -> &'static [&'static str] {
    if SYNC_CALLS.contains(&name) {
        &[]
    } else if name.starts_with("execa") || name == "$" {
        &EXECA_SIGNALS
    } else {
        &NODE_SIGNALS
    }
}

fn message(method: &str) -> String {
    let shown = display_name(method);
    if SYNC_CALLS.contains(&method) {
        let sentence = TAIL.replacen("This code waits", "This call waits", 1);
        format!("Give {shown} a positive timeout, such as {{ timeout: 30_000 }}. {sentence}")
    } else {
        format!("Give {shown} a deadline: {{ timeout: 30_000 }} or {{ signal: AbortSignal.timeout(30_000) }}. {TAIL}")
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let program = view.program();
    let mut bindings = with_promisified(program, &subprocess_bindings(program));
    let events = module_bindings(program, &EVENTS);
    let mut found = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "VariableDeclarator" => {
                if let Some((name, method)) = promisified_binding(node, &bindings) {
                    bindings.named.insert(name, method);
                }
            }
            "CallExpression" => {
                let Some(method) = node.node("callee").and_then(|callee| callee_method(callee, &bindings)) else {
                    continue;
                };
                let is_tag = node
                    .parent()
                    .is_some_and(|parent| parent.is("TaggedTemplateExpression") && parent.node("tag") == Some(node));
                if is_tag || !waits(env, node, &method, &events) {
                    continue;
                }
                let options = options_argument(env, node, COMMAND_ONLY.contains(&method.as_str()));
                if lacks_deadline(env, node, options, signal_keys(&method)) {
                    found.push((node, method));
                }
            }
            "TaggedTemplateExpression" => {
                let Some((method, call)) = node.node("tag").and_then(|tag| template_tag(tag, &bindings)) else {
                    continue;
                };
                if !(SYNC_CALLS.contains(&method.as_str()) || is_awaited(env, node)) {
                    continue;
                }
                let lacks = call.is_none_or(|call| {
                    let options = call.list("arguments").first().copied().flatten();
                    lacks_deadline(env, call, options, signal_keys(&method))
                });
                if lacks {
                    found.push((node, method));
                }
            }
            _ => {}
        }
    }
    for (node, method) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message(&method));
    }
}
