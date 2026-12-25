//! `no-raised-test-timeout`: a test, hook or runner setting that declares a timeout past the ceilings of the test
//! project, or one the file does not write as a number. Ported from `no-raised-test-timeout.mts`; the ceilings are
//! the `test-ceiling` and `hook-ceiling` settings.
use super::raised_fix::raised_timeout_fix;
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::fixes::{Fixes, Suggestion};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_quality::test_calls::chain_of;
use crate::typescript::rules::whole_lists::json_text::is_named_member;

const RULE: &str = "no-raised-test-timeout";
const TEST_FUNCTIONS: [&str; 4] = ["it", "test", "describe", "suite"];
const TEST_FACTORY_MEMBERS: [&str; 5] = ["each", "for", "runIf", "skipIf", "extend"];
const TEST_HOOKS: [&str; 6] = ["beforeAll", "beforeEach", "afterAll", "afterEach", "before", "after"];
const HOOK_TIMEOUT_KEYS: [&str; 2] = ["hookTimeout", "teardownTimeout"];
const TIMEOUT_KEYS: [&str; 4] = ["timeout", "testTimeout", "hookTimeout", "teardownTimeout"];

struct Timeout<'v> {
    node: Node<'v>,
    hook: bool,
}

/// `registrationRoot`: the identifier a chain of members and calls starts from.
fn registration_root(node: Node) -> Option<String> {
    let links = chain_of(Some(node), |link| match link.kind() {
        "MemberExpression" => link.node("object"),
        "CallExpression" => link.node("callee"),
        _ => None,
    });
    links
        .last()
        .filter(|root| root.is("Identifier"))
        .and_then(|root| root.name())
        .map(|name| name.into_owned())
}

fn is_test_function(name: Option<&str>) -> bool {
    name.is_some_and(|name| TEST_FUNCTIONS.contains(&name))
}

fn timeout_properties<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Vec<(Node<'v>, String)> {
    let Some(object) = env
        .resolve_constant(node)
        .filter(|resolved| resolved.is("ObjectExpression"))
    else {
        return Vec::new();
    };
    object
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property") && !property.flag("computed"))
        .filter_map(|property| {
            let key = property
                .node("key")
                .filter(|key| key.is("Identifier"))?
                .name()?
                .into_owned();
            TIMEOUT_KEYS.contains(&key.as_str()).then_some((property, key))
        })
        .collect()
}

fn value_timeouts<'v>(properties: Vec<(Node<'v>, String)>, hook: bool) -> Vec<Timeout<'v>> {
    properties
        .into_iter()
        .filter_map(|(property, key)| {
            property.node("value").map(|node| Timeout {
                node,
                hook: hook || HOOK_TIMEOUT_KEYS.contains(&key.as_str()),
            })
        })
        .collect()
}

fn first_argument_timeouts<'v>(call: Node<'v>) -> Vec<Timeout<'v>> {
    call.nodes("arguments")
        .into_iter()
        .take(1)
        .map(|node| Timeout { node, hook: false })
        .collect()
}

fn global_timeouts<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Option<Vec<Timeout<'v>>> {
    let callee = call.node("callee");
    if is_named_member(callee, "vi", "setConfig") {
        let first = call.nodes("arguments").first().copied();
        return Some(value_timeouts(timeout_properties(env, first), false));
    }
    is_named_member(callee, "jest", "setTimeout").then(|| first_argument_timeouts(call))
}

fn is_chained_timeout(call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    if callee.node("property").and_then(|property| property.name()).as_deref() != Some("timeout") {
        return false;
    }
    let Some(object) = callee.node("object") else {
        return false;
    };
    object.is("ThisExpression") || is_test_function(registration_root(object).as_deref())
}

fn argument_timeouts<'v>(env: Env<'_, '_, 'v>, argument: Node<'v>, hook: bool) -> Vec<Timeout<'v>> {
    if is_function_node(argument) {
        return Vec::new();
    }
    let properties = timeout_properties(env, Some(argument));
    if !properties.is_empty() {
        return value_timeouts(properties, hook);
    }
    if env
        .resolve_constant(Some(argument))
        .is_some_and(|resolved| resolved.is("ObjectExpression"))
    {
        return Vec::new();
    }
    vec![Timeout { node: argument, hook }]
}

fn is_factory_call(callee: Node) -> bool {
    let member = if callee.is("MemberExpression") && !callee.flag("computed") {
        callee.node("property").and_then(|property| property.name())
    } else {
        None
    };
    member.is_some_and(|member| TEST_FACTORY_MEMBERS.contains(&member.as_ref()))
}

const RUNNERS: [&str; 6] = [
    "@jest/globals",
    "@playwright/test",
    "bun:test",
    "mocha",
    "node:test",
    "vitest",
];

/// Whether the name is declared in the file, or imported from a module that is not a test runner.
fn is_other_function<'v>(env: Env<'_, '_, 'v>, callee: Node<'v>) -> bool {
    let Some(definition) = defs(env.scopes, callee).into_iter().next() else {
        return false;
    };
    let source = definition
        .node
        .parent()
        .and_then(|declaration| declaration.node("source"))
        .and_then(|source| source.text("value").map(|value| value.into_owned()));
    !(definition.kind == DefKind::ImportBinding && source.is_some_and(|source| RUNNERS.contains(&source.as_str())))
}

fn registers_callback<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> bool {
    let Some(first) = call.nodes("arguments").first().copied() else {
        return false;
    };
    if is_function_node(first) {
        return true;
    }
    defs(env.scopes, first)
        .into_iter()
        .next()
        .is_some_and(|definition| match definition.kind {
            DefKind::FunctionName => true,
            DefKind::Variable => definition.node.node("init").is_some_and(is_function_node),
            _ => false,
        })
}

fn timeout_nodes<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Vec<Timeout<'v>> {
    if let Some(global) = global_timeouts(env, call) {
        return global;
    }
    if is_chained_timeout(call) {
        return first_argument_timeouts(call);
    }
    let Some(callee) = call.node("callee") else {
        return Vec::new();
    };
    let root = registration_root(callee);
    if is_factory_call(callee) {
        return Vec::new();
    }
    let arguments = call.nodes("arguments");
    if callee.is("Identifier")
        && root.as_deref().is_some_and(|root| TEST_HOOKS.contains(&root))
        && (!is_other_function(env, callee) || registers_callback(env, call))
    {
        return arguments
            .get(1)
            .into_iter()
            .flat_map(|argument| argument_timeouts(env, *argument, true))
            .collect();
    }
    if !(is_test_function(root.as_deref()) && arguments.iter().any(|argument| is_function_node(*argument))) {
        return Vec::new();
    }
    arguments
        .iter()
        .skip(1)
        .flat_map(|argument| argument_timeouts(env, *argument, false))
        .collect()
}

fn message(unknown: bool, kind: &str, ceiling: u64) -> String {
    if unknown {
        format!(
            "Give the {kind} timeout as a number between 1 and {ceiling} ms written in this file, or keep the default."
        )
    } else {
        format!(
            "Keep the {kind} timeout between 1 and {ceiling} ms for this test project. Make the test faster or configure its named project timeout in tools.tests.timeouts."
        )
    }
}

fn ceiling(context: &Context, key: &str) -> Option<u64> {
    context.setting(&format!("{RULE}.{key}"))?.parse().ok()
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let (Some(test_ceiling), Some(hook_ceiling)) = (ceiling(context, "test-ceiling"), ceiling(context, "hook-ceiling"))
    else {
        return;
    };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found: Vec<(Node, String, Fixes)> = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        for Timeout { node, hook } in timeout_nodes(env, call) {
            let limit = if hook { hook_ceiling } else { test_ceiling };
            let kind = if hook { "hook" } else { "test" };
            match env.constant_number(Some(node)) {
                None => found.push((node, message(true, kind, limit), Fixes::default())),
                Some(value) if value <= 0.0 || value > limit as f64 => {
                    let edits = raised_timeout_fix(context, node).into_iter().collect::<Vec<_>>();
                    let suggest = if edits.is_empty() {
                        Vec::new()
                    } else {
                        vec![Suggestion {
                            message_id: "dropTimeout".into(),
                            data: None,
                            edits,
                        }]
                    };
                    found.push((
                        node,
                        message(false, kind, limit),
                        Fixes {
                            fix: Vec::new(),
                            suggest,
                        },
                    ));
                }
                Some(_) => {}
            }
        }
    }
    for (node, text, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), text, &fixes);
    }
}
