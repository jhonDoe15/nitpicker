//! `no-child-exit-event`: waiting for a child process on `exit` when its output or exit code is used. Ported from
//! `no-child-exit-event.mts`.
use super::child_events::{
    awaits_inside, child_of, collected_output, defaults_exit_code, discards_output, listener, listens_for,
    tests_signal, uses_any,
};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::bindings::subprocess_bindings;
use crate::typescript::rules::support::nodes::enclosing_function;

const RULE: &str = "no-child-exit-event";
const MESSAGE: &str = "'exit' can fire before the child's stdout and stderr are drained, so the last chunk of output is lost, and a child killed by a signal passes code null, which a default such as `code ?? 0` turns into success. Wait on 'close' with (code, signal) and treat a signal or a missing code as failure, or use `events.once(child, 'close')`. An 'exit' listener that only logs or cleans up and reads no output is fine.";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let program = view.program();
    let bindings = subprocess_bindings(program);
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(heard) = listener(call).filter(|heard| heard.event == "exit") else {
            continue;
        };
        let Some(child) = child_of(env, heard.receiver, &bindings) else {
            continue;
        };
        let scope = enclosing_function(child.node).unwrap_or(program);
        let closes = child
            .text
            .as_deref()
            .is_some_and(|text| listens_for(env, scope, text, "close"));
        let collected = child
            .text
            .as_deref()
            .map(|text| collected_output(env, scope, text))
            .unwrap_or_default();
        if !closes
            && !awaits_inside(heard.handler)
            && !tests_signal(heard.handler)
            && !discards_output(&child)
            && (uses_any(heard.handler, &collected) || defaults_exit_code(heard.handler))
        {
            found.push(call);
        }
    }
    for call in found {
        context.report_range(RULE, call.start(), Some(call.end()), MESSAGE.to_string());
    }
}
