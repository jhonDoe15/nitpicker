//! no-focused-tests, no-disabled-tests, no-commented-out-tests and no-mocks-import of eslint-plugin-jest 29.17.0 (MIT),
//! with the plugin's messages and report nodes. They take no options and run on the jest walk of `mod.rs`.
use super::calls::{Calls, Kind, Parsed};
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, is_named, string_node};
use regex::Regex;
use std::sync::OnceLock;

pub const FOCUSED: &str = "jest/no-focused-tests";
pub const DISABLED: &str = "jest/no-disabled-tests";
pub const COMMENTED: &str = "jest/no-commented-out-tests";
pub const MOCKS: &str = "jest/no-mocks-import";

const SKIPPED_TEST: &str = "Tests should not be skipped";
const MOCKS_MESSAGE: &str = "Mocks should not be manually imported from a __mocks__ directory. Instead use `jest.mock` and import from the original module path";

/// The call and import rules of this file that a file turns on.
pub struct JestTests {
    focused: bool,
    disabled: bool,
    mocks: bool,
}

fn member_named(members: &[Node], name: &str) -> Option<usize> {
    members
        .iter()
        .position(|member| accessor(Some(*member)).as_deref() == Some(name))
}

/// `isMockImportLiteral`: a string whose path has a `__mocks__` segment.
fn is_mock_path(node: Option<Node>) -> bool {
    string_node(node).is_some_and(|path| path.split('/').any(|segment| segment == "__mocks__"))
}

impl JestTests {
    pub fn new(on: &[&str]) -> Option<Self> {
        let rules = JestTests {
            focused: on.contains(&FOCUSED),
            disabled: on.contains(&DISABLED),
            mocks: on.contains(&MOCKS),
        };
        (rules.focused || rules.disabled || rules.mocks).then_some(rules)
    }

    pub fn call<'v>(&self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        if self.mocks
            && is_named(node.node("callee"), "require")
            && is_mock_path(node.nodes("arguments").first().copied())
        {
            let argument = node.nodes("arguments")[0];
            found.push((
                MOCKS,
                Place::Range(argument.start(), argument.end()),
                MOCKS_MESSAGE.to_string(),
            ));
        }
        if self.disabled && is_named(node.node("callee"), "pending") && calls.is_global(node, "pending") {
            found.push((
                DISABLED,
                Place::Range(node.start(), node.end()),
                SKIPPED_TEST.to_string(),
            ));
        }
        let Some(parsed) = calls.call(node) else { return };
        let Parsed::Call(call) = &*parsed else { return };
        if self.focused && matches!(call.kind, Kind::Test | Kind::Describe) {
            focused(
                call.name
                    .starts_with('f')
                    .then_some(call.head)
                    .or_else(|| member_named(&call.members, "only").map(|at| call.members[at])),
                found,
            );
        }
        if !self.disabled {
            return;
        }
        if call.kind == Kind::Test && node.nodes("arguments").len() < 2 && member_named(&call.members, "todo").is_none()
        {
            found.push((
                DISABLED,
                Place::Range(node.start(), node.end()),
                "Test is missing function argument".to_string(),
            ));
        }
        if call.name.starts_with('x') || member_named(&call.members, "skip").is_some() {
            found.push((
                DISABLED,
                Place::Range(node.start(), node.end()),
                SKIPPED_TEST.to_string(),
            ));
        }
    }

    /// An `import` declaration or expression of a `__mocks__` path.
    pub fn import(&self, node: Node, found: &mut Found) {
        if self.mocks && is_mock_path(node.node("source")) {
            found.push((MOCKS, Place::Range(node.start(), node.end()), MOCKS_MESSAGE.to_string()));
        }
    }
}

fn focused(at: Option<Node>, found: &mut Found) {
    if let Some(at) = at {
        found.push((
            FOCUSED,
            Place::Range(at.start(), at.end()),
            "Unexpected focused test".to_string(),
        ));
    }
}

/// `hasTests`: a comment whose text holds a test, suite or focused/skipped variant call on one of its lines. JavaScript's
/// `\w` under the `u` flag is ASCII, so the class is spelled out.
pub fn has_tests(value: &str) -> bool {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN
        .get_or_init(|| {
            Regex::new(r#"(?m)^\s*[xf]?(test|it|describe)(\.[0-9A-Za-z_]+|\[['"][0-9A-Za-z_]+['"]\])?\s*\("#)
                .expect("pattern")
        })
        .is_match(value)
}
