//! SWL_SLEEP_WITH_LOCK_HELD, measured: a call of `Thread.sleep` (any overload, also through a value of type `Thread`)
//! where a monitor is held (see `monitors.rs`). One finding per method, on the first such call. `TimeUnit.sleep`, a
//! `sleep` called through a subclass of `Thread` and a held `java.util.concurrent` lock do not count.
use super::super::{Context, place};
use super::monitors;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "SWL_SLEEP_WITH_LOCK_HELD";
const THREAD: &str = "java.lang.Thread";

fn thread_sleep(context: &Context, call: Node) -> bool {
    call.kind() == "method_invocation"
        && call
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "sleep")
        && context.resolver.resolve_call(call).is_some_and(|found| {
            found.declaring == THREAD && matches!(found.receiver.erased(), Type::Class(name, _) if name == THREAD)
        })
}

pub fn check<'a>(context: &Context<'a>, own: &str, method: Node<'a>, nodes: &[Node<'a>], label: &str) {
    let found = nodes
        .iter()
        .copied()
        .find(|node| thread_sleep(context, *node) && !monitors::held(context, own, method, *node).is_empty());
    if let Some(call) = found {
        let message = format!("{label} calls Thread.sleep() with a lock held");
        context.report_listed(
            PATTERN,
            call,
            monitors::line(context, call),
            message,
            place::function(label),
            2,
            vec![label.to_string()],
        );
    }
}
