//! no-identical-title: one title twice among the tests, or the suites, of one suite.
use super::calls::{Calls, Dialect, Kind, Parsed};
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, string_node};

#[derive(Default)]
struct Suite {
    describes: Vec<String>,
    tests: Vec<String>,
}

/// Vitest reports the call, with its own messages; jest reports the title argument.
pub struct IdenticalTitle {
    rule: &'static str,
    dialect: Dialect,
    stack: Vec<Suite>,
}

impl IdenticalTitle {
    pub fn new(dialect: Dialect, rule: &'static str) -> Self {
        IdenticalTitle {
            rule,
            dialect,
            stack: vec![Suite::default()],
        }
    }

    pub fn call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        let current = self.stack.len().checked_sub(1);
        let Some(parsed) = calls.call(node) else { return };
        let Parsed::Call(call) = &*parsed else { return };
        let opens_suite = if self.dialect == Dialect::Jest {
            call.kind == Kind::Describe
        } else {
            call.name == "describe" || call.name == "suite"
        };
        if opens_suite {
            self.stack.push(Suite::default());
        }
        if call
            .members
            .iter()
            .any(|member| matches!(accessor(Some(*member)).as_deref(), Some("each" | "for")))
        {
            return;
        }
        let argument = node.nodes("arguments").first().copied();
        let Some(title) = string_node(argument) else { return };
        let Some(suite) = current.and_then(|at| self.stack.get_mut(at)) else {
            return;
        };
        let jest = self.dialect == Dialect::Jest;
        let at = argument.filter(|_| jest).unwrap_or(node);
        let rule = self.rule;
        let mut report = |message: &str| found.push((rule, Place::Range(at.start(), at.end()), message.to_string()));
        if call.kind == Kind::Test {
            if suite.tests.contains(&title) {
                report(if jest {
                    "Test title is used multiple times in the same describe block"
                } else {
                    "Test is used multiple times in the same describe(suite) block"
                });
            }
            suite.tests.push(title.clone());
        }
        if call.kind != Kind::Describe {
            return;
        }
        if suite.describes.contains(&title) {
            report(if jest {
                "Describe block title is used multiple times in the same describe block"
            } else {
                "Describe is used multiple times in the same describe(suite) block"
            });
        }
        suite.describes.push(title);
    }

    pub fn exit_call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if calls.is(node, &[Kind::Describe]) {
            self.stack.pop();
        }
    }
}
