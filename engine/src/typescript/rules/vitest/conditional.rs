//! no-conditional-expect and no-conditional-in-test.
use super::calls::{Calls, Dialect, Kind};
use super::{Found, Place, test_calls_of_function};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::testing_library::nodes::{accessor, is_named};
use serde_json::Value as Json;

const IN_TEST_RULE: &str = "vitest/no-conditional-in-test";
pub const CONDITIONALS: [&str; 5] = [
    "CatchClause",
    "IfStatement",
    "SwitchStatement",
    "ConditionalExpression",
    "LogicalExpression",
];

/// The walk's state, as the rule keeps it between the listeners ESLint calls.
pub struct ConditionalExpect {
    rule: &'static str,
    message: &'static str,
    expect_assertions: bool,
    depth: i64,
    in_test: bool,
    in_catch: bool,
    assertions: f64,
}

fn is_catch_call(node: Node) -> bool {
    node.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression") && accessor(callee.node("property")).as_deref() == Some("catch")
    })
}

/// `Number(value)` of a literal, for `expect.assertions(n)`.
fn number(literal: Node) -> f64 {
    match literal.get("value") {
        Value::Number(value) => value,
        Value::Bool(value) => f64::from(u8::from(value)),
        Value::Null => {
            if literal.has("regex") && literal.get("regex") != Value::Null {
                f64::NAN
            } else {
                0.0
            }
        }
        _ => literal.text("value").map_or(f64::NAN, |text| {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                0.0
            } else {
                trimmed.parse().unwrap_or(f64::NAN)
            }
        }),
    }
}

impl ConditionalExpect {
    /// Jest's rule has no `expectAssertions` option and a message of its own.
    pub fn new(options: &[Json], dialect: Dialect, rule: &'static str) -> Self {
        let jest = dialect == Dialect::Jest;
        let expect_assertions = !jest
            && options
                .first()
                .and_then(|given| given.get("expectAssertions"))
                .and_then(Json::as_bool)
                .unwrap_or(false);
        let message = if jest {
            "Avoid calling `expect` conditionally`"
        } else {
            "Avoid calling `expect` inside conditional statements"
        };
        ConditionalExpect {
            rule,
            message,
            expect_assertions,
            depth: 0,
            in_test: false,
            in_catch: false,
            assertions: 0.0,
        }
    }

    pub fn function<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if !test_calls_of_function(node, calls).is_empty() {
            self.in_test = true;
        }
    }

    fn counts_assertions(&mut self, node: Node) {
        let Some(callee) = node.node("callee").filter(|callee| callee.is("MemberExpression")) else {
            return;
        };
        if !is_named(callee.node("object"), "expect") || !is_named(callee.node("property"), "assertions") {
            return;
        }
        if let [only] = node.nodes("arguments").as_slice()
            && only.is("Literal")
        {
            self.assertions = number(*only);
        }
    }

    pub fn call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        let kind = calls.kind(node);
        if kind == Some(Kind::Test) {
            self.in_test = true;
        }
        if is_catch_call(node) {
            self.in_catch = true;
        }
        if self.expect_assertions && self.in_test {
            self.counts_assertions(node);
        }
        if self.in_test && kind == Some(Kind::Expect) && self.depth > 0 && self.assertions == 0.0 {
            found.push((
                self.rule,
                Place::Range(node.start(), node.end()),
                self.message.to_string(),
            ));
        }
        if self.in_catch && kind == Some(Kind::Expect) {
            found.push((
                self.rule,
                Place::Range(node.start(), node.end()),
                self.message.to_string(),
            ));
        }
    }

    pub fn exit_call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if calls.is(node, &[Kind::Test]) {
            self.in_test = false;
            self.assertions = 0.0;
        }
        if is_catch_call(node) {
            self.in_catch = false;
        }
    }

    pub fn enter_conditional(&mut self) {
        if self.in_test {
            self.depth += 1;
        }
    }

    pub fn exit_conditional(&mut self) {
        if self.in_test {
            self.depth -= 1;
        }
    }
}

/// no-conditional-in-test: an `if` right in the body of a test's callback.
pub fn if_in_test<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
    let call = node
        .parent()
        .and_then(|block| block.parent())
        .and_then(|function| function.parent())
        .filter(|call| call.is("CallExpression"));
    if call.is_some_and(|call| calls.is(call, &[Kind::Test])) {
        found.push((
            IN_TEST_RULE,
            Place::Range(node.start(), node.end()),
            "Remove conditional tests".to_string(),
        ));
    }
}

/// Jest's no-conditional-in-test: any `if`, `switch`, ternary or logical expression inside a test call, and optional
/// chaining when `allowOptionalChaining` is false.
pub struct JestConditionalInTest {
    rule: &'static str,
    allow_optional_chaining: bool,
    in_test: bool,
}

impl JestConditionalInTest {
    pub fn new(options: &[Json], rule: &'static str) -> Self {
        let allow_optional_chaining = options
            .first()
            .and_then(|given| given.get("allowOptionalChaining"))
            .and_then(Json::as_bool)
            .unwrap_or(true);
        JestConditionalInTest {
            rule,
            allow_optional_chaining,
            in_test: false,
        }
    }

    pub fn call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if calls.is(node, &[Kind::Test]) {
            self.in_test = true;
        }
    }

    pub fn exit_call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if calls.is(node, &[Kind::Test]) {
            self.in_test = false;
        }
    }

    pub fn conditional(&self, node: Node, found: &mut Found) {
        let reported = matches!(
            node.kind(),
            "IfStatement" | "SwitchStatement" | "ConditionalExpression" | "LogicalExpression"
        ) || !self.allow_optional_chaining && node.is("ChainExpression");
        if self.in_test && reported {
            found.push((
                self.rule,
                Place::Range(node.start(), node.end()),
                "Avoid having conditionals in tests".to_string(),
            ));
        }
    }
}
