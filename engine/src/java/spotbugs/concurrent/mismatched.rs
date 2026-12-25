//! MWN_MISMATCHED_WAIT and MWN_MISMATCHED_NOTIFY, measured: in a method (or lambda) that has a `synchronized` block,
//! a `wait`, `notify` or `notifyAll` call on a monitor that is none of the monitors held there (see `monitors.rs`),
//! also when none is held, and a call with no receiver being on `this`. A method whose only lock is its own
//! `synchronized` modifier is not looked at. One finding per method and pattern, on the first such call, priority 3.
use super::super::{Context, place};
use super::monitors::{self, Monitor};
use tree_sitter::Node;

pub const WAIT: &str = "MWN_MISMATCHED_WAIT";
pub const NOTIFY: &str = "MWN_MISMATCHED_NOTIFY";
pub const PATTERNS: &[&str] = &[WAIT, NOTIFY];

pub fn check<'a>(context: &Context<'a>, own: &str, method: Node<'a>, nodes: &[Node<'a>], label: &str) {
    if !monitors::locks(context, method, nodes) {
        return;
    }
    let (mut wait, mut notify) = (false, false);
    for call in nodes.iter().copied() {
        let Some(which) = monitors::monitor_call(context, call) else {
            continue;
        };
        let (done, pattern, text) = if which == Monitor::Wait {
            (&mut wait, WAIT, "wait()")
        } else {
            (&mut notify, NOTIFY, "notify()")
        };
        if *done
            || !context.wants(&[pattern])
            || monitors::held(context, own, method, call).contains(&monitors::target(context, method, call))
        {
            continue;
        }
        *done = true;
        context.report_listed(
            pattern,
            call,
            monitors::line(context, call),
            format!("Mismatched {text} in {label}"),
            place::function(label),
            3,
            vec![label.to_string()],
        );
    }
}
