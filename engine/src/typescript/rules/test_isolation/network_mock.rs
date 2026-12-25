//! `no-unhandled-request-passthrough`: a mock server of `msw/node` that sends a request no handler matches to the
//! real network.
use super::mock_servers::{guards_unhandled, is_server, unhandled_choice};
use crate::typescript::rules::Context;

/// An app under test that is called through `supertest` makes requests no handler should have to match.
const OWN_REQUESTS: [&str; 2] = ["'supertest'", "\"supertest\""];
const RULE: &str = "no-unhandled-request-passthrough";
const MESSAGE: &str = "This mock server sends a request that no handler matches to the real network, so a test can depend on a live service and pass or fail with it. Listen with `onUnhandledRequest: 'error'`.";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    if !text.contains("listen") || guards_unhandled(text) || OWN_REQUESTS.iter().any(|import| text.contains(import)) {
        return;
    }
    let path = context.file.path;
    let found: Vec<(u32, u32)> = view
        .nodes()
        .filter(|node| node.is("CallExpression"))
        .filter_map(|call| {
            let callee = call
                .node("callee")
                .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
            let server = callee.node("object").filter(|object| object.is("Identifier"))?;
            let listens = callee.node("property")?.name().as_deref() == Some("listen");
            (listens && unhandled_choice(call).passes() && is_server(scopes, server, path))
                .then(|| (call.start(), call.end()))
        })
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
