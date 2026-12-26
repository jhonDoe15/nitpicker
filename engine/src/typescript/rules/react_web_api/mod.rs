//! Rules of `eslint-plugin-react-web-api` on the shared parse, reported under their plugin names; the preset adds
//! its hints when it replays them. Each rule looks at the calls inside an effect's setup or cleanup callback.
mod listeners;
mod observers;
mod timers;
mod values;

use super::react_x::{callee_name, unwrap};
use super::support::static_value::calls::take_unsure;
use super::support::view::Node;
use super::{Context, Reported};
use crate::engine::finding::Finding;
use crate::typescript::rules::support::nodes::is_function;
use std::cell::Cell;

pub const RULES: &[&str] = &[
    listeners::RULE,
    timers::INTERVAL,
    timers::TIMEOUT,
    observers::RESIZE,
    observers::INTERSECTION,
];

const HAND_BACK: &str = "_HandBack";

thread_local! {
    static GAVE_UP: Cell<bool> = const { Cell::new(false) };
}

/// The answer, marked as one the plugin may not give: the file goes back to the ESLint rule.
fn give_up<T>(answer: T) -> T {
    GAVE_UP.with(|gave_up| gave_up.set(true));
    answer
}

pub fn check(context: &mut Context) {
    let checks: [(&str, fn(&mut Context)); 5] = [
        (listeners::RULE, listeners::check),
        (timers::INTERVAL, timers::interval),
        (timers::TIMEOUT, timers::timeout),
        (observers::RESIZE, observers::resize),
        (observers::INTERSECTION, observers::intersection),
    ];
    for (rule, run) in checks {
        if context.selected.contains(&rule) {
            checked(context, rule, run);
        }
    }
}

/// Runs one rule, and hands the file back to its ESLint rule when a value it compared is one the engine cannot
/// work out but the plugin would.
fn checked(context: &mut Context, rule: &str, run: fn(&mut Context)) {
    take_unsure();
    GAVE_UP.with(|gave_up| gave_up.set(false));
    let before = context.findings.len();
    run(context);
    if take_unsure() | GAVE_UP.with(|gave_up| gave_up.replace(false)) {
        context.findings.truncate(before);
        let file = context.display().to_string();
        let finding = Finding {
            file,
            line: 1,
            column: 1,
            rule: HAND_BACK.into(),
            message: rule.to_string(),
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        context.findings.push(Reported::from(finding));
    }
}

/// `/use\w*Effect/u` on the file's text, the plugin's first test.
fn names_an_effect(text: &str) -> bool {
    let bytes = text.as_bytes();
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    text.match_indices("use").any(|(at, _)| {
        let mut end = at + 3;
        while end < bytes.len() && word(bytes[end]) {
            end += 1;
        }
        text[at + 3..end].contains("Effect")
    })
}

/// `isUseEffectLikeCall`: a call of a function named like `useEffect`.
fn is_effect_call(node: Node) -> bool {
    node.is("CallExpression")
        && callee_name(node).is_some_and(|name| {
            let middle = name.strip_prefix("use").and_then(|rest| rest.strip_suffix("Effect"));
            middle.is_some_and(|middle| middle.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'))
        })
}

/// `isUseEffectSetupCallback`.
fn is_setup(node: Option<Node>) -> bool {
    let Some(expression) = node.map(unwrap) else {
        return false;
    };
    expression.parent().is_some_and(|call| {
        call.is("CallExpression") && call.list("arguments").first() == Some(&Some(expression)) && is_effect_call(call)
    })
}

/// `isUseEffectCleanupCallback`.
fn is_cleanup(node: Node) -> bool {
    let expression = unwrap(node);
    let enclosing = expression.ancestors().find(|ancestor| is_function(*ancestor));
    let returned = expression.ancestors().find(|ancestor| ancestor.is("ReturnStatement"));
    if enclosing != returned.and_then(|statement| statement.ancestors().find(|ancestor| is_function(*ancestor))) {
        return false;
    }
    is_setup(enclosing)
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Setup,
    Cleanup,
}

/// The closest function around the node that is an effect's setup or cleanup callback, with which it is: the last
/// entry of the plugin's function stack that is not `"other"`.
fn phase_of(node: Node) -> Option<(Phase, Node)> {
    node.ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .find_map(|function| {
            if is_setup(Some(function)) {
                Some((Phase::Setup, function))
            } else {
                is_cleanup(function).then_some((Phase::Cleanup, function))
            }
        })
}
