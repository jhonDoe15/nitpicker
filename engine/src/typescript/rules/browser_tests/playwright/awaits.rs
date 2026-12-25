//! missing-playwright-await without options: a `waitFor...` page method, a `test.step` or an `expect` with a retrying
//! matcher (or `expect.poll`) whose promise nothing awaits, returns or hands on.
use super::calls::{Calls, FnCall};
use super::{is_identifier, is_page_method, string_value};
use crate::typescript::rules::browser_tests::Found;
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const RULE: &str = "playwright/missing-playwright-await";
const HINT: &str = " Without `await`, the test moves on (or ends) before the action or the retrying assertion \
finishes, so its failure is lost or lands in another test. Await it: `await expect(locator).toBeVisible()`.";
const WAIT_FOR_METHODS: [&str; 9] = [
    "waitForConsoleMessage",
    "waitForDownload",
    "waitForEvent",
    "waitForFileChooser",
    "waitForFunction",
    "waitForPopup",
    "waitForRequest",
    "waitForResponse",
    "waitForWebSocket",
];
const AWAITABLE_MATCHERS: [&str; 39] = [
    "toBeChecked",
    "toBeDisabled",
    "toBeEnabled",
    "toEqualText",
    "toEqualUrl",
    "toEqualValue",
    "toHaveFocus",
    "toHaveSelector",
    "toHaveSelectorCount",
    "toHaveText",
    "toMatchAttribute",
    "toMatchComputedStyle",
    "toMatchText",
    "toMatchTitle",
    "toMatchURL",
    "toMatchValue",
    "toPass",
    "toBeAttached",
    "toBeEditable",
    "toBeEmpty",
    "toBeFocused",
    "toBeHidden",
    "toBeInViewport",
    "toBeOK",
    "toBeVisible",
    "toContainText",
    "toHaveAccessibleErrorMessage",
    "toHaveAttribute",
    "toHaveCSS",
    "toHaveClass",
    "toHaveCount",
    "toHaveId",
    "toHaveJSProperty",
    "toHaveScreenshot",
    "toHaveTitle",
    "toHaveURL",
    "toHaveValue",
    "toHaveValues",
    "toContainClass",
];
const VALID_PARENTS: [&str; 3] = ["AwaitExpression", "ReturnStatement", "ArrowFunctionExpression"];
const PROMISE_COMBINATORS: [&str; 4] = ["all", "allSettled", "race", "any"];

pub fn check<'v>(call: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
    if !found.wants(RULE) {
        return;
    }
    let scopes = calls.scopes;
    if is_page_method(call, &|name| WAIT_FOR_METHODS.contains(&name)) {
        if !Validity::new(scopes).valid(call) {
            let method = string_value(call.node("callee").and_then(|callee| callee.node("property")));
            found.report(RULE, call, &format!("'{method}' must be awaited or returned."), HINT);
        }
        return;
    }
    let Some(parsed) = calls
        .parse(call)
        .filter(|parsed| parsed.kind == "step" || parsed.kind == "expect")
    else {
        return;
    };
    let Some(name) = awaited_name(&parsed) else { return };
    if !Validity::new(scopes).valid(call) {
        let head = parsed.head;
        let at = head
            .parent()
            .filter(|parent| parent.is("MemberExpression"))
            .unwrap_or(head);
        found.report(RULE, at, &format!("'{name}' must be awaited or returned."), HINT);
    }
}

/// `getCallType`: the name the message gives a call that must be awaited.
fn awaited_name(call: &FnCall) -> Option<String> {
    if call.kind == "step" {
        return Some("test.step".to_string());
    }
    let poll = call
        .modifiers
        .iter()
        .any(|modifier| string_value(Some(*modifier)) == "poll");
    if poll {
        return Some("expect.poll".to_string());
    }
    AWAITABLE_MATCHERS
        .contains(&call.matcher_name.as_str())
        .then(|| call.matcher_name.clone())
}

fn is_promise_accessor(node: Node) -> bool {
    node.is("MemberExpression")
        && node.node("property").is_some_and(|property| {
            property.is("Identifier") && matches!(property.name().as_deref(), Some("then" | "catch" | "finally"))
        })
}

struct Validity<'s, 'a, 'v> {
    scopes: &'s Scopes<'a, 'v>,
    visited: HashSet<u32>,
}

impl<'s, 'a, 'v> Validity<'s, 'a, 'v> {
    fn new(scopes: &'s Scopes<'a, 'v>) -> Self {
        Validity {
            scopes,
            visited: HashSet::new(),
        }
    }

    /// `isVariableConsumed`.
    fn consumed(&mut self, variable: SymbolId) -> bool {
        for reference in self.scopes.references(variable) {
            if !(reference.read || reference.as_type) {
                continue;
            }
            let Some(parent) = reference.identifier.parent() else {
                continue;
            };
            if self.visited.contains(&parent.index) {
                continue;
            }
            if VALID_PARENTS.contains(&parent.kind()) {
                return true;
            }
            if parent.is("VariableDeclarator") {
                if self.valid(reference.identifier) {
                    return true;
                }
                continue;
            }
            if self.valid(parent) {
                return true;
            }
        }
        false
    }

    /// `checkValidity`: whether the promise of a node is awaited, returned or handed to something that is.
    fn valid(&mut self, node: Node<'v>) -> bool {
        let Some(parent) = node.parent() else { return false };
        if !self.visited.insert(parent.index) {
            return false;
        }
        let kind = parent.kind();
        if VALID_PARENTS.contains(&kind) {
            return true;
        }
        if is_promise_accessor(parent)
            && let Some(call) = parent.parent().filter(|outer| outer.is("CallExpression"))
        {
            return self.valid(call);
        }
        let callee = parent.node("callee");
        if kind == "CallExpression" && callee == Some(node) && is_promise_accessor(node) {
            return self.valid(parent);
        }
        if matches!(
            kind,
            "ArrayExpression" | "ConditionalExpression" | "ChainExpression" | "SpreadElement"
        ) {
            return self.valid(parent);
        }
        let combinator = callee
            .filter(|callee| callee.is("MemberExpression"))
            .is_some_and(|member| {
                is_identifier(member.node("object"), Some("Promise"))
                    && member.node("property").is_some_and(|property| {
                        property.is("Identifier")
                            && property
                                .name()
                                .is_some_and(|name| PROMISE_COMBINATORS.contains(&name.as_ref()))
                    })
            });
        if kind == "CallExpression" && combinator {
            return true;
        }
        let object_of = kind == "MemberExpression" && parent.node("object") == Some(node);
        if object_of {
            return self.valid(parent);
        }
        if kind == "CallExpression" && (callee == Some(node) || is_identifier(callee, Some("expect"))) {
            return self.valid(parent);
        }
        if kind == "VariableDeclarator" {
            return declared_variables(self.scopes, parent)
                .into_iter()
                .any(|variable| self.consumed(variable));
        }
        let left = parent.node("left").filter(|left| left.is("Identifier"));
        if kind == "AssignmentExpression"
            && parent.node("right") == Some(node)
            && let Some(left) = left
        {
            let Some(name) = left.name() else { return false };
            return self
                .scopes
                .variable_by_name(&name, node.start())
                .is_some_and(|variable| self.consumed(variable));
        }
        false
    }
}
