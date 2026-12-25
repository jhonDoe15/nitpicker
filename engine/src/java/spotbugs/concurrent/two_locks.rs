//! TLW_TWO_LOCK_WAIT, measured: a call of `wait` with two different monitors held (see `monitors.rs`), in a class
//! where some method also calls `notify` or `notifyAll` with two different monitors held; without such a call
//! SpotBugs stays silent. One finding per `wait` call, on its line, priority 1.
use super::super::{Context, place};
use super::monitors::{self, Monitor};
use tree_sitter::Node;

pub const PATTERN: &str = "TLW_TWO_LOCK_WAIT";

fn calls<'a>(context: &Context<'a>, own: &str, method: Node<'a>, nodes: &[Node<'a>], which: Monitor) -> Vec<Node<'a>> {
    nodes
        .iter()
        .copied()
        .filter(|node| {
            monitors::monitor_call(context, *node) == Some(which)
                && monitors::held(context, own, method, *node).len() >= 2
        })
        .collect()
}

/// Whether a method of the class (a lambda too) notifies with two monitors held.
pub fn armed<'a>(context: &Context<'a>, own: &str, method: Node<'a>, nodes: &[Node<'a>]) -> bool {
    !calls(context, own, method, nodes, Monitor::Notify).is_empty()
}

pub fn check<'a>(context: &Context<'a>, own: &str, method: Node<'a>, nodes: &[Node<'a>], label: &str) {
    for call in calls(context, own, method, nodes, Monitor::Wait) {
        let message = format!("wait() with two locks held in {label}");
        context.report_listed(
            PATTERN,
            call,
            monitors::line(context, call),
            message,
            place::function(label),
            1,
            vec![label.to_string()],
        );
    }
}
