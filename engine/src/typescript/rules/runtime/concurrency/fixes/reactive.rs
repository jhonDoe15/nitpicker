//! `concurrencyLimitFix` (`concurrency-limit-fix.mts`): the concurrency argument of an RxJS operator without a limit.
use super::FAN_OUT_LIMIT;
use crate::typescript::rules::Context;
use crate::typescript::rules::lookups::rxjs::Rxjs;
use crate::typescript::rules::support::fixes::edits::{appending_argument, has_comment_in};
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::Node;

fn has_comment_outside_arguments(context: &Context, call: Node, arguments: &[Node]) -> bool {
    let after = call.node("callee").map_or(call.start(), |callee| callee.end());
    context.file.program.comments.iter().any(|comment| {
        let (start, end) = (comment.span.start, comment.span.end);
        after <= start
            && end <= call.end()
            && !arguments
                .iter()
                .any(|argument| argument.start() <= start && start < argument.end())
    })
}

fn replacing_limit<'v>(context: &Context, rxjs: &Rxjs<'_, '_, '_, 'v>, limit: Node<'v>) -> Option<Edit> {
    let unlimited = !rxjs.is_selector(limit) && rxjs.is_unlimited(limit);
    (unlimited && !has_comment_in(context, limit.start(), limit.end()))
        .then(|| Edit::replace(limit.start(), limit.end(), FAN_OUT_LIMIT.to_string()))
}

fn limiting_edit<'v>(
    context: &Context,
    rxjs: &Rxjs<'_, '_, '_, 'v>,
    (call, operator): (Node<'v>, &str),
) -> Option<Edit> {
    let arguments = call.nodes("arguments");
    let is_spread = |argument: &Node| argument.is("SpreadElement");
    if has_comment_outside_arguments(context, call, &arguments) {
        return None;
    }
    let appended = || appending_argument(context, call, &FAN_OUT_LIMIT.to_string());
    match (operator, arguments.as_slice()) {
        ("merge", [.., last]) if is_spread(last) => appended(),
        ("mergeAll", []) => appended(),
        ("mergeAll" | "mergeMap" | "flatMap", given) if given.iter().any(is_spread) => None,
        ("mergeAll", [limit, ..]) | ("mergeMap" | "flatMap", [_, limit]) => replacing_limit(context, rxjs, *limit),
        ("mergeMap" | "flatMap", [_]) => appended(),
        _ => None,
    }
}

pub fn concurrency_limit_fix<'v>(context: &Context, rxjs: &Rxjs<'_, '_, '_, 'v>, call: (Node<'v>, &str)) -> Fixes {
    let mut fixes = Fixes::suggestion("limit", limiting_edit(context, rxjs, call));
    for suggestion in &mut fixes.suggest {
        suggestion.data = Some(vec![("limit".to_string(), FAN_OUT_LIMIT.to_string())]);
    }
    fixes
}
