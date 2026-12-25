//! `no-undefined-orm-filter`: a bulk write in a teardown hook filtered by a variable that only a setup step or a
//! test assigns. Teardown still runs when that step fails, the client drops the `undefined` filter and the write
//! matches every row.
mod filters;
mod guards;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use filters::filtered_names;
use std::borrow::Cow;

const RULE: &str = "no-undefined-orm-filter";
const BULK_WRITES: [&str; 2] = ["deleteMany", "updateMany"];
const TEARDOWNS: [&str; 3] = ["after", "afterAll", "afterEach"];
const SETUPS: [&str; 5] = ["before", "beforeAll", "beforeEach", "it", "test"];
const ONCE_SETUPS: [&str; 2] = ["before", "beforeAll"];
const SUITES: [&str; 3] = ["context", "describe", "suite"];
pub(super) const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];

fn message(name: &str, method: &str) -> String {
    format!(
        "`{name}` has no value until a setup step or a test assigns it. If that fails, this teardown still runs, the \
         client drops the `undefined` condition and `{method}` matches rows it should leave. Give it its value where it \
         is declared, or return early when it is missing."
    )
}

fn called_name(call: Node) -> Option<String> {
    let mut callee = call.node("callee")?;
    while callee.is("CallExpression") {
        callee = callee.node("callee")?;
    }
    if callee.is("MemberExpression") {
        let property = callee.node("property")?.name()?;
        if TEARDOWNS.contains(&property.as_ref()) || SETUPS.contains(&property.as_ref()) || property == "describe" {
            return Some(property.into_owned());
        }
        callee = callee.node("object")?;
    }
    callee.name().map(Cow::into_owned)
}

fn passed_to(function: Node, names: &[&str]) -> bool {
    FUNCTIONS.contains(&function.kind())
        && function.parent().is_some_and(|parent| {
            parent.is("CallExpression") && called_name(parent).is_some_and(|name| names.contains(&name.as_str()))
        })
}

pub(super) fn in_setup(node: Node) -> bool {
    node.ancestors().any(|ancestor| passed_to(ancestor, &SETUPS))
}

fn suite_of(node: Node<'_>) -> Option<Node<'_>> {
    node.ancestors().find(|ancestor| passed_to(*ancestor, &SUITES))
}

/// Whether `node:test` is imported: it still runs nested teardowns after a file-level `before` failed.
fn uses_node_test(node: Node) -> bool {
    node.ancestors().last().is_some_and(|program| {
        program.nodes("body").into_iter().any(|statement| {
            statement
                .node("source")
                .is_some_and(|source| source.text("value").is_some_and(|value| value == "node:test"))
        })
    })
}

/// Whether the file, or a suite around the teardown's own, assigns it in its one-time setup: when that setup fails,
/// the runner skips the nested suite with its hooks, so the teardown only runs once the value is there.
pub(super) fn set_by_outer_setup(write: Node, teardown: Node) -> bool {
    let Some(setup) = write.ancestors().find(|ancestor| passed_to(*ancestor, &ONCE_SETUPS)) else {
        return false;
    };
    if write
        .ancestors()
        .take_while(|ancestor| *ancestor != setup)
        .any(|ancestor| ancestor.is("TryStatement"))
    {
        return false;
    }
    let Some(own) = suite_of(teardown) else { return false };
    match setup.ancestors().find(|ancestor| FUNCTIONS.contains(&ancestor.kind())) {
        None => !uses_node_test(setup),
        Some(outer) => passed_to(outer, &SUITES) && outer != own && outer.contains(teardown),
    }
}

fn teardown_of(call: Node<'_>) -> Option<Node<'_>> {
    call.ancestors().find(|ancestor| passed_to(*ancestor, &TEARDOWNS))
}

pub(super) fn bulk_write(node: Node<'_>) -> Option<(String, Node<'_>)> {
    let callee = node
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let method = callee.node("property")?.name()?.into_owned();
    let delegate = callee.node("object")?;
    let argument = node.list("arguments").first().copied().flatten()?;
    (BULK_WRITES.contains(&method.as_str()) && delegate.is("MemberExpression") && argument.is("ObjectExpression"))
        .then_some((method, argument))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some((method, argument)) = bulk_write(node) else {
            continue;
        };
        let Some(teardown) = teardown_of(node) else { continue };
        for (name, value) in filtered_names(scopes, argument) {
            let Some(symbol) = scopes.referenced(value) else {
                continue;
            };
            if filters::unset_until_later(scopes, symbol, teardown) && !guards::guarded(scopes, symbol, node, teardown)
            {
                found.push((value, message(&name, &method)));
            }
        }
    }
    for (value, message) in found {
        context.report_range(RULE, value.start(), Some(value.end()), message);
    }
}
