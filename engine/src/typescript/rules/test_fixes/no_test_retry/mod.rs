//! `no-test-retry`: retry counts set through test options, `vi.setConfig`, `test.describe.configure`,
//! `jest.retryTimes` or Mocha's `this.retries`, unless every value switches retrying off.
mod fix;
mod sites;
mod values;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::test_assertions::unowned_async::nodes::module_bindings;
use crate::typescript::rules::support::view::Node;
use sites::retry_nodes;
use values::is_off_everywhere;

const RULE: &str = "no-test-retry";
const MESSAGE: &str = "Remove the retry: a test that passes on a later attempt hides a flaky or racy test. Fix the cause, such as waiting on the condition instead of a delay or isolating shared state.";
const TEST_MODULES: [&str; 4] = ["vitest", "@jest/globals", "@playwright/test", "mocha"];

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let bindings = module_bindings(view.program(), &TEST_MODULES);
    let mut reported: Vec<Node> = Vec::new();
    let mut found: Vec<(Node, Fixes)> = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        for retry in retry_nodes(scopes, call, &bindings) {
            if reported.contains(&retry) || is_off_everywhere(scopes, retry) {
                continue;
            }
            reported.push(retry);
            found.push((retry, Fixes::fix(fix::retry_fix(context, retry).into_iter().collect())));
        }
    }
    for (retry, fixes) in found {
        context.report_fixing(RULE, (retry.start(), Some(retry.end())), MESSAGE.to_string(), &fixes);
    }
}
