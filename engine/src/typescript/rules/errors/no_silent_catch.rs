use super::catches::after_try::falls_through_to_a_failure;
use super::catches::handling::handles_in_body;
use super::catches::shapes::caught_references;
use super::silent::flow::Flow;
use super::silent::logs::Logs;
use crate::typescript::rules::Context;

const MESSAGE: &str = "This catch discards the failure: logging it, voiding it or returning a default is not handling it. Rethrow an Error subclass with `{ cause: error }`, return a failure result (`return { kind: 'malformed-json' }`), or answer with an error response. An exception fits only when dropping it is intended.";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let logs = Logs { scopes };
    let silent: Vec<(u32, u32)> = view
        .nodes()
        .filter(|node| node.is("CatchClause"))
        .filter(|handler| {
            let mut flow = Flow {
                logs: &logs,
                handler: *handler,
                seen: Vec::new(),
            };
            !(handles_in_body(&logs, *handler)
                || falls_through_to_a_failure(&logs, *handler)
                || caught_references(scopes, *handler)
                    .into_iter()
                    .any(|reference| flow.is_used(reference)))
        })
        .map(|handler| (handler.start(), handler.end()))
        .collect();
    for (start, end) in silent {
        context.report_range("no-silent-catch", start, Some(end), MESSAGE.to_string());
    }
}
