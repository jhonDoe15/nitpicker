mod responses;
mod sdk;
mod stable;

use super::Context;
use super::support::view::Node;

const RULE: &str = "no-ignored-cloud-batch-failure";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let found: Vec<(Node, &sdk::Operation)> = view
        .nodes()
        .filter(|node| node.is("CallExpression"))
        .filter_map(|call| sdk::operation(scopes, call).map(|operation| (call, operation)))
        .filter(|(call, _)| responses::discarded(scopes, *call))
        .collect();
    for (call, operation) in found {
        let fields = operation.fields.join("` or `");
        let message = format!(
            concat!(
                "`{}` can succeed while some items fail. Read `{}` from its response and retry or report ",
                "the failed items before returning success; request-level catches and SDK retries ",
                "do not handle partial failures."
            ),
            operation.command, fields
        );
        context.report_range(RULE, call.start(), Some(call.end()), message);
    }
}
