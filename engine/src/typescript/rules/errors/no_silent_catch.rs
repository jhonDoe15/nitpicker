use super::catches::handling::handles_in_body;
use super::catches::shapes::{caught_references, is_use};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const MESSAGE: &str = "This catch discards the failure: logging it, voiding it or returning a default is not handling it. Rethrow an Error subclass with `{ cause: error }`, return a failure result (`return { kind: 'malformed-json' }`), or answer with an error response. An exception fits only when dropping it is intended.";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let silent: Vec<(u32, u32)> = view
        .nodes()
        .filter(|node| node.is("CatchClause"))
        .filter(|handler| !(handles_in_body(*handler) || caught_references(scopes, *handler).into_iter().any(|reference| is_use(reference, *handler))))
        .map(|handler| (handler.start(), handler.end()))
        .collect();
    for (start, end) in silent {
        context.report_range("no-silent-catch", start, Some(end), MESSAGE.to_string());
    }
}
