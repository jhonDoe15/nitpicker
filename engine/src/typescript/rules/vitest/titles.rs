//! no-identical-title: one title twice among the tests, or the suites, of one suite.
use super::calls::{Calls, Kind, Parsed};
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, string_node};

const RULE: &str = "vitest/no-identical-title";

#[derive(Default)]
struct Suite {
    describes: Vec<String>,
    tests: Vec<String>,
}

pub struct IdenticalTitle {
    stack: Vec<Suite>,
}

impl IdenticalTitle {
    pub fn new() -> Self {
        IdenticalTitle { stack: vec![Suite::default()] }
    }

    pub fn call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        let current = self.stack.len().checked_sub(1);
        let Some(parsed) = calls.call(node) else { return };
        let Parsed::Call(call) = &*parsed else { return };
        if call.name == "describe" || call.name == "suite" {
            self.stack.push(Suite::default());
        }
        if call.members.iter().any(|member| matches!(accessor(Some(*member)).as_deref(), Some("each" | "for"))) {
            return;
        }
        let Some(title) = string_node(node.nodes("arguments").first().copied()) else { return };
        let Some(suite) = current.and_then(|at| self.stack.get_mut(at)) else { return };
        let mut report = |message: &str| found.push((RULE, Place::Range(node.start(), node.end()), message.to_string()));
        if call.kind == Kind::Test {
            if suite.tests.contains(&title) {
                report("Test is used multiple times in the same describe(suite) block");
            }
            suite.tests.push(title.clone());
        }
        if call.kind != Kind::Describe {
            return;
        }
        if suite.describes.contains(&title) {
            report("Describe is used multiple times in the same describe(suite) block");
        }
        suite.describes.push(title);
    }

    pub fn exit_call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if calls.is(node, &[Kind::Describe]) {
            self.stack.pop();
        }
    }
}
