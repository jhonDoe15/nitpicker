//! `container-pause-requires-finally-unpause` and `bounded-container-teardown`: container calls the test fixtures
//! wrap (`withPausedContainer`, `teardownContainer`). The fixture module itself is skipped (the `fixture` setting).
mod fixes;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_span::Span;
use regex::Regex;
use std::sync::LazyLock;

const PAUSE_RULE: &str = "container-pause-requires-finally-unpause";
const STOP_RULE: &str = "bounded-container-teardown";
const PAUSE_MESSAGE: &str = "Pause a container inside a try block with a finally unpause, or use withPausedContainer.";
const STOP_MESSAGE: &str = "Stop containers through teardownContainer rather than directly in teardown hooks.";
const TEARDOWN_HOOKS: [&str; 2] = ["afterAll", "afterEach"];

static CONTAINER_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)container|agent").expect("pattern"));
static CONTAINER_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Started\w*Container|TestAgent").expect("pattern"));

fn is_fixture(context: &Context, rule: &str) -> bool {
    context.setting(&format!("{rule}.fixture")) == Some("true")
}

/// The name of `object.name` when it is written without brackets.
fn member_property<'v>(callee: Node<'v>) -> Option<std::borrow::Cow<'v, str>> {
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return None;
    }
    callee.node("property").and_then(|property| property.name())
}

fn is_guarded_by_finally(call: Node) -> bool {
    call.ancestors().any(|ancestor| {
        ancestor.is("TryStatement")
            && ancestor.node("finalizer").is_some()
            && ancestor.node("block").is_some_and(|block| block.contains(call))
    })
}

pub fn container_pause_requires_finally_unpause(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if is_fixture(context, PAUSE_RULE) {
        return;
    }
    let found: Vec<(u32, u32, Fixes)> = view
        .nodes()
        .filter(|node| node.is("CallExpression") && node.list("arguments").is_empty())
        .filter(|node| node.node("callee").and_then(member_property).as_deref() == Some("pause"))
        .filter(|node| !is_guarded_by_finally(*node))
        .map(|node| {
            (
                node.start(),
                node.end(),
                Fixes::fix(fixes::pause_fix(context, scopes, node).into_iter().collect()),
            )
        })
        .collect();
    for (start, end, fixes) in found {
        context.report_fixing(PAUSE_RULE, (start, Some(end)), PAUSE_MESSAGE.to_string(), &fixes);
    }
}

/// `hasContainerType`: the variable the name resolves to is declared with a `StartedXContainer` or `TestAgent` type.
fn has_container_type(context: &Context, scopes: &Scopes, identifier: Node) -> bool {
    let Some(name) = identifier.name() else { return false };
    let Some(symbol) = scopes.variable_by_name(&name, identifier.start()) else {
        return false;
    };
    scopes.defs(symbol).iter().any(|definition| {
        definition.name.node("typeAnnotation").is_some_and(|annotation| {
            CONTAINER_TYPE.is_match(context.text(Span::new(annotation.start(), annotation.end())))
        })
    })
}

fn is_container_expression(context: &Context, scopes: &Scopes, node: Node) -> bool {
    if node.is("Identifier") {
        return node.name().is_some_and(|name| CONTAINER_NAME.is_match(&name))
            || has_container_type(context, scopes, node);
    }
    member_property(node).is_some_and(|property| CONTAINER_NAME.is_match(&property))
}

fn is_inside_teardown_hook(call: Node) -> bool {
    call.ancestors().any(|ancestor| {
        ancestor.is("CallExpression")
            && ancestor.node("callee").is_some_and(|callee| {
                callee.is("Identifier")
                    && callee
                        .name()
                        .is_some_and(|name| TEARDOWN_HOOKS.contains(&name.as_ref()))
            })
            && ancestor.nodes("arguments").into_iter().any(|argument| {
                (argument.is("ArrowFunctionExpression") || argument.is("FunctionExpression")) && argument.contains(call)
            })
    })
}

pub fn bounded_container_teardown(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if is_fixture(context, STOP_RULE) {
        return;
    }
    let found: Vec<(u32, u32, Fixes)> = view
        .nodes()
        .filter(|node| node.is("CallExpression") && is_inside_teardown_hook(*node))
        .filter_map(|node| {
            let callee = node.node("callee").map(|callee| {
                if callee.is("ChainExpression") {
                    callee.node("expression").unwrap_or(callee)
                } else {
                    callee
                }
            })?;
            let stops = member_property(callee).as_deref() == Some("stop")
                && callee
                    .node("object")
                    .is_some_and(|object| is_container_expression(context, scopes, object));
            stops.then(|| {
                (
                    node.start(),
                    node.end(),
                    Fixes::fix(fixes::teardown_fix(context, scopes, node, callee).into_iter().collect()),
                )
            })
        })
        .collect();
    for (start, end, fixes) in found {
        context.report_fixing(STOP_RULE, (start, Some(end)), STOP_MESSAGE.to_string(), &fixes);
    }
}
