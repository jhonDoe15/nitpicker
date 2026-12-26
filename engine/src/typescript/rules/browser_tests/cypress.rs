//! no-assigning-return-values, no-async-tests and no-pause of eslint-plugin-cypress.
use super::Found;
use crate::typescript::rules::support::view::{Node, View};
use std::borrow::Cow;

const ASSIGNED: &str = "cypress/no-assigning-return-values";
const ASYNC: &str = "cypress/no-async-tests";
const PAUSE: &str = "cypress/no-pause";

const ASSIGNED_HINT: &str = ": a command only queues work, so the variable holds a chain and not the element or value. \
Use the value in `.then((value) => ...)` or an alias (`.as('row')` and `cy.get('@row')`).";
const ASYNC_HINT: &str = ": Cypress runs commands from its own queue, so an `async` test or hook mixes two orders of \
execution and can finish before its commands run. Chain the commands without `async`.";
const PAUSE_HINT: &str = ": `cy.pause()` stops the run for a debugger. Delete the call, and step through the run in \
the Cypress app instead.";

/// The commands whose value may be kept, and what a plain JavaScript object answers for any name besides: the
/// plugin looks names up in an object literal, so the names `Object.prototype` holds count as allowed too.
const ALLOWED: [&str; 16] = [
    "now",
    "spy",
    "state",
    "stub",
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

pub fn check(view: &View, found: &mut Found) {
    for node in view.nodes() {
        match node.kind() {
            "VariableDeclaration" if found.wants(ASSIGNED) => {
                if node.nodes("declarations").into_iter().any(is_command_declaration) {
                    found.report(
                        ASSIGNED,
                        node,
                        "Do not assign the return value of a Cypress command",
                        ASSIGNED_HINT,
                    );
                }
            }
            "Identifier" if found.wants(ASYNC) => {
                if matches!(node.name().as_deref(), Some("cy" | "Cypress")) {
                    async_tests(node, found);
                }
            }
            "CallExpression" if found.wants(PAUSE) => {
                let pause = node.node("callee").and_then(|callee| callee.node("property"));
                if is_root_cypress(node)
                    && pause.is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some("pause"))
                {
                    found.report(PAUSE, node, "Do not use cy.pause command", PAUSE_HINT);
                }
            }
            _ => {}
        }
    }
}

fn allowed(name: Option<&str>) -> bool {
    name.is_some_and(|name| ALLOWED.contains(&name))
}

fn property_name(member: Option<Node>) -> Option<String> {
    member
        .and_then(|member| member.node("property"))
        .and_then(|property| property.name())
        .map(Cow::into_owned)
}

/// `isCypressCommandExpression`: a call or `new` whose callee chain starts at `cy`, unless the command, or the first
/// command of the chain, is one whose value may be kept.
fn is_command_expression(expression: Node, variable: Option<&str>) -> bool {
    let Some(mut object) = expression.node("callee").and_then(|callee| callee.node("object")) else {
        return false;
    };
    while let Some(callee) = object.node("callee") {
        match callee.node("object") {
            Some(next) => object = next,
            None => return false,
        }
    }
    let command = property_name(expression.node("callee"));
    let first = property_name(object.parent()).or_else(|| variable.map(str::to_string));
    if command.is_some() && (allowed(command.as_deref()) || allowed(first.as_deref())) {
        return false;
    }
    object.is("Identifier") && object.name().as_deref() == Some("cy")
}

fn is_assignment(expression: Node, variable: Option<&str>) -> bool {
    if expression.is("ConditionalExpression") {
        let branch = |key| {
            expression
                .node(key)
                .is_some_and(|branch| is_assignment(branch, variable))
        };
        return branch("consequent") || branch("alternate");
    }
    is_command_expression(expression, variable)
}

fn is_command_declaration(declarator: Node) -> bool {
    let Some(init) = declarator.node("init") else {
        return false;
    };
    let name = declarator
        .node("id")
        .filter(|id| id.is("Identifier"))
        .and_then(|id| id.name());
    is_assignment(init, name.as_deref())
}

/// Every async `it` or `test` call around a use of `cy` or `Cypress`, outermost first, once for each use.
fn async_tests(identifier: Node, found: &mut Found) {
    let mut tests: Vec<Node> = identifier
        .ancestors()
        .filter(|ancestor| is_async_test(*ancestor))
        .collect();
    tests.reverse();
    for test in tests {
        found.report(
            ASYNC,
            test,
            "Avoid using async functions with Cypress tests",
            ASYNC_HINT,
        );
    }
}

fn is_async_test(call: Node) -> bool {
    let named = call.is("CallExpression")
        && call
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && matches!(callee.name().as_deref(), Some("it" | "test")));
    let arguments = call.list("arguments");
    named && arguments.len() >= 2 && arguments[1].is_some_and(|second| second.flag("async"))
}

/// `isRootCypress` as no-pause calls it, without type information: a call whose callee chain of calls reaches `cy`.
fn is_root_cypress(call: Node) -> bool {
    let mut call = call;
    loop {
        if !call.is("CallExpression") {
            return false;
        }
        let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
            return false;
        };
        let Some(object) = callee.node("object") else {
            return false;
        };
        if object.is("Identifier") && object.name().as_deref() == Some("cy") {
            return true;
        }
        call = object;
    }
}
