//! no-focused-tests of @vitest/eslint-plugin 1.6.27 (MIT), with the plugin's message and report node: an `only` member
//! of an `it`, `test` or `describe` call, or else the key of an `only: true` property in the call's options argument.
//! It runs on the vitest walk of `mod.rs`. The plugin's fix is not ported: nitpicker reports this rule without one.
use super::calls::{Calls, Parsed};
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::accessor;

pub const RULE: &str = "vitest/no-focused-tests";
const MESSAGE: &str = "Focused tests are not allowed";
const FOCUSABLE: [&str; 3] = ["it", "test", "describe"];

pub fn call<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
    let Some(parsed) = calls.call(node) else { return };
    let Parsed::Call(call) = &*parsed else { return };
    if !FOCUSABLE.contains(&call.name.as_str()) {
        return;
    }
    let only = call
        .members
        .iter()
        .copied()
        .find(|member| accessor(Some(*member)).as_deref() == Some("only"));
    if let Some(at) = only.or_else(|| only_property_key(node)) {
        found.push((RULE, Place::Range(at.start(), at.end()), MESSAGE.to_string()));
    }
}

/// `findVitestModeProperty(node, 'only')?.key`: the last `only` property of an object literal second argument, when its
/// value is the literal `true`.
fn only_property_key(node: Node) -> Option<Node> {
    let options = node
        .nodes("arguments")
        .get(1)
        .copied()
        .filter(|argument| argument.is("ObjectExpression"))?;
    let property = options
        .nodes("properties")
        .into_iter()
        .rev()
        .find(|property| property.is("Property") && accessor(property.node("key")).as_deref() == Some("only"))?;
    let value = property.node("value")?;
    (value.is("Literal") && value.text("raw").as_deref() == Some("true"))
        .then(|| property.node("key"))
        .flatten()
}
