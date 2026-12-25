mod collections;
mod depends;

use super::test_calls::{callback_owner, enclosing_function, is_suite_call};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, Value};
use collections::shared_constants;
use std::collections::HashSet;

const RULE: &str = "no-shared-test-state";
const RESET_HOOKS: [&str; 2] = ["beforeEach", "afterEach"];
const MOCK_OBJECTS: [&str; 2] = ["jest", "vi"];
const MOCK_METHODS: [&str; 4] = ["mock", "doMock", "unstable_mockModule", "hoisted"];

fn identifier_name(node: Option<Node>) -> Option<String> {
    node.filter(|node| node.is("Identifier"))
        .and_then(|node| node.name())
        .map(|name| name.into_owned())
}

/// `calleeParts`: the object and property names of a callee, or the name of a plain identifier.
fn callee_parts(callee: Node) -> (Option<String>, Option<String>) {
    if callee.is("Identifier") {
        return (None, identifier_name(Some(callee)));
    }
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return (None, None);
    }
    (
        identifier_name(callee.node("object")),
        identifier_name(callee.node("property")),
    )
}

/// `resetNames`: the names a `beforeEach` or `afterEach` assigns, and the names a hoisted mock factory reads.
fn reset_names(call: Node, reset: &mut HashSet<String>) {
    let Some(callee) = call.node("callee") else { return };
    let (object, property) = callee_parts(callee);
    let property = property.unwrap_or_default();
    let hook = RESET_HOOKS.contains(&property.as_str());
    let mock = object.is_some_and(|object| MOCK_OBJECTS.contains(&object.as_str()))
        && MOCK_METHODS.contains(&property.as_str());
    if !(hook || mock) {
        return;
    }
    for argument in call.nodes("arguments") {
        for node in argument.subtree() {
            let name = if hook {
                let plain = node.is("AssignmentExpression") && node.text("operator").as_deref() == Some("=");
                plain.then(|| identifier_name(node.node("left"))).flatten()
            } else {
                identifier_name(Some(node).filter(|node| !is_name_only(*node)))
            };
            reset.extend(name);
        }
    }
}

/// A property name of a plain member or object key, which reads no variable.
fn is_name_only(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    let plain = !parent.flag("computed");
    (parent.is("MemberExpression") && parent.node("property") == Some(node) && plain)
        || (parent.is("Property") && parent.node("key") == Some(node) && plain && !parent.flag("shorthand"))
}

fn declares_shared_state(declaration: Node) -> bool {
    let Some(owner) = enclosing_function(declaration) else {
        return true;
    };
    let call = callback_owner(Some(owner));
    call.is_some_and(is_suite_call) && owner.node("body").is_some() && owner.node("body") == declaration.parent()
}

fn is_top_level_or_suite_level(declaration: Node) -> bool {
    let Some(parent) = declaration.parent() else {
        return false;
    };
    parent.is("Program")
        || parent.is("ExportNamedDeclaration")
        || (parent.is("BlockStatement") && declares_shared_state(declaration))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut reset = HashSet::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        reset_names(call, &mut reset);
    }
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("VariableDeclaration")) {
        if node.text("kind").as_deref() != Some("let") || !is_top_level_or_suite_level(node) {
            continue;
        }
        for declarator in node.nodes("declarations") {
            let id = declarator.node("id").filter(|id| id.is("Identifier"));
            if declarator.get("init") == Value::Null {
                continue;
            }
            if let Some(id) = id.filter(|id| !reset.contains(id.name().unwrap_or_default().as_ref())) {
                let message = format!(
                    "Shared mutable state makes tests depend on their order. Keep `{}` inside the test, or declare it without a value and set it in `beforeEach`.",
                    id.name().unwrap_or_default()
                );
                found.push((declarator.start(), declarator.end(), message));
            }
        }
    }
    for (declarator, name) in shared_constants(view, scopes, &reset) {
        let message = format!(
            "Shared mutable state makes tests depend on their order, and a constant can still be changed. Keep `{name}` inside the test, or create it again in `beforeEach`."
        );
        found.push((declarator.start(), declarator.end(), message));
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
