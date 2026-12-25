//! `no-early-wait-on-started-work`: a wait for work started earlier that comes before independent work, where the
//! result is first used only after it. Ported from `no-early-wait-on-started-work.mts`.
use super::started_work::early_waits;
use crate::typescript::rules::Context;
use crate::typescript::rules::effects::tags::words_of;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::forget_references;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::{kind, type_flags};

const RULE: &str = "no-early-wait-on-started-work";
const SYNCHRONIZING: [&str; 30] = [
    "lock",
    "mutex",
    "barrier",
    "ready",
    "init",
    "initialized",
    "shutdown",
    "flush",
    "close",
    "closed",
    "drain",
    "drained",
    "limit",
    "limiter",
    "sleep",
    "delay",
    "wait",
    "done",
    "exit",
    "exited",
    "end",
    "ended",
    "finish",
    "finished",
    "complete",
    "completed",
    "completion",
    "settled",
    "stop",
    "stopped",
];

fn guarded_by_try(block: Node) -> bool {
    block
        .parent()
        .is_some_and(|parent| parent.is("TryStatement") && parent.node("block") == Some(block))
}

fn is_promise(types: &mut Types, handle: Node) -> bool {
    let compiler_kind = if handle.is("Identifier") {
        kind::IDENTIFIER
    } else {
        kind::PROPERTY_ACCESS_EXPRESSION
    };
    let Some(found) = types.type_of_node(compiler_kind, handle.start(), handle.end()) else {
        return false;
    };
    let Some(plain) = types.non_nullable(&found) else {
        return false;
    };
    let parts = if plain.flags & type_flags::UNION != 0 {
        types.parts(&plain).to_vec()
    } else {
        vec![plain]
    };
    parts
        .iter()
        .all(|part| types.symbol(part).is_some_and(|symbol| symbol.name == "Promise"))
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let text = context.file.text;
    let env = Env { scopes, source: text };
    forget_references();
    let mut found = Vec::new();
    for block in view
        .nodes()
        .filter(|node| node.is("BlockStatement") && !guarded_by_try(*node))
    {
        for early in early_waits(env, block) {
            let task = &text[early.handle.start() as usize..early.handle.end() as usize];
            if words_of(task).iter().any(|word| SYNCHRONIZING.contains(&word.as_str())) {
                continue;
            }
            let promise = is_promise(&mut types.borrow_mut(), early.handle);
            if types.borrow().refused.is_some() {
                forget_references();
                return;
            }
            if !promise {
                continue;
            }
            let next = &text[early.next.start() as usize..early.next.end() as usize];
            let next = next.split('\n').next().unwrap_or_default();
            let message = format!(
                "`await {task}` waits here for work started earlier, but its result is first used after independent work that starts at `{next}`. While this waits, nothing else runs. Move the wait to where the result is first used, so that the independent work overlaps with the task. An exception fits only when the later work relies on the task having finished (shared state, a file or row the task writes, a required order)."
            );
            found.push((early.wait.start(), early.wait.end(), message));
        }
    }
    forget_references();
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
