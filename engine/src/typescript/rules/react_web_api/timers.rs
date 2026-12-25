//! `react-web-api/no-leaked-interval` and `react-web-api/no-leaked-timeout`: a timer started in an effect callback
//! whose id is never kept, or never given to the clearing call.
use super::values::{enclosing_target, target_equal};
use super::{callee_name, phase_of};
use crate::typescript::rules::Context;

pub const INTERVAL: &str = "react-web-api/no-leaked-interval";
pub const TIMEOUT: &str = "react-web-api/no-leaked-timeout";

struct Timer {
    rule: &'static str,
    start: &'static str,
    clear: &'static str,
    unkept: &'static str,
    leaked: &'static str,
}

const INTERVAL_TIMER: Timer = Timer {
    rule: INTERVAL,
    start: "setInterval",
    clear: "clearInterval",
    unkept: "A 'setInterval' must be assigned to a variable for proper cleanup.",
    leaked: "A 'setInterval' created in 'useEffect' must be cleared with 'clearInterval' in the cleanup function.",
};

const TIMEOUT_TIMER: Timer = Timer {
    rule: TIMEOUT,
    start: "setTimeout",
    clear: "clearTimeout",
    unkept: "A 'setTimeout' must be assigned to a variable for proper cleanup.",
    leaked: "A 'setTimeout' created in 'useEffect' must be cleared with 'clearTimeout' in the cleanup function.",
};

pub fn interval(context: &mut Context) {
    run(context, &INTERVAL_TIMER);
}

pub fn timeout(context: &mut Context) {
    run(context, &TIMEOUT_TIMER);
}

fn run(context: &mut Context, timer: &Timer) {
    if !context.file.text.contains(timer.start) {
        return;
    }
    let Some((view, scopes)) = context.estree else { return };
    let (mut started, mut cleared) = (Vec::new(), Vec::new());
    for call in view.program().subtree().filter(|node| node.is("CallExpression")) {
        let Some(name) = callee_name(call).filter(|name| name == timer.start || name == timer.clear) else {
            continue;
        };
        if phase_of(call).is_none() {
            continue;
        }
        if name == timer.clear {
            cleared.extend(call.nodes("arguments").into_iter().next());
            continue;
        }
        match enclosing_target(call) {
            Some(id) => started.push((call, id)),
            None => context.report_range(timer.rule, call.start(), Some(call.end()), timer.unkept.to_string()),
        }
    }
    for (call, id) in started {
        if !cleared.iter().any(|cleared| target_equal(scopes, id, *cleared)) {
            context.report_range(timer.rule, call.start(), Some(call.end()), timer.leaked.to_string());
        }
    }
}
