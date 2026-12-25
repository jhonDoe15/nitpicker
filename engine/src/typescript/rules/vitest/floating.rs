//! valid-expect-in-promise of eslint-plugin-jest 29.17.0 (MIT): a promise chain with an `expect` in a callback that the
//! test neither returns nor awaits. Like the plugin, the rule follows only a chain that is a statement, a variable or
//! an assignment directly in a test callback, and leaves a test that takes a `done` callback alone.
use super::calls::{Calls, Kind, Parsed, node_name, top_most_call};
use super::jest_calls::is_function_expression;
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, is_named};

pub const RULE: &str = "jest/valid-expect-in-promise";

#[derive(Default)]
pub struct FloatingPromise {
    in_done_test: bool,
    /// One entry per promise chain call entered and not left, innermost last: whether an `expect` was seen in it.
    chains: Vec<bool>,
}

/// `isPromiseChainCall`: `.then` with one or two arguments, `.catch` or `.finally` with one.
fn is_chain_call(node: Node) -> bool {
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    let count = node.nodes("arguments").len();
    count > 0
        && match accessor(callee.node("property")).as_deref() {
            Some("then") => count < 3,
            Some("catch" | "finally") => count < 2,
            _ => false,
        }
}

fn parsed_kind<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) -> Option<(Kind, bool)> {
    match calls.call(node).as_deref() {
        Some(Parsed::Call(call)) => Some((
            call.kind,
            call.members
                .iter()
                .any(|member| accessor(Some(*member)).as_deref() == Some("each")),
        )),
        _ => None,
    }
}

/// `isTestCaseCallWithCallbackArg`: a test whose callback takes `done`, or an untagged `each` test, which the plugin
/// does not follow.
fn takes_done<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) -> bool {
    let Some((Kind::Test, each)) = parsed_kind(node, calls) else {
        return false;
    };
    let tagged = node
        .node("callee")
        .is_some_and(|callee| callee.is("TaggedTemplateExpression"));
    if each && !tagged {
        return true;
    }
    let callback = node
        .nodes("arguments")
        .get(1)
        .copied()
        .filter(|callback| is_function_expression(*callback));
    callback.is_some_and(|callback| callback.nodes("params").len() == 1 + usize::from(each))
}

/// `isPromiseMethodThatUsesValue`: an `await` or `return` of the value, alone or in `Promise.all`, `Promise.allSettled`,
/// `Promise.resolve` or `Promise.reject`.
fn uses_value(node: Node, name: &str) -> bool {
    let Some(argument) = node.node("argument") else {
        return false;
    };
    let arguments = argument.nodes("arguments");
    if argument.is("CallExpression") && !arguments.is_empty() {
        let called = node_name(argument).unwrap_or_default();
        if matches!(called.as_str(), "Promise.all" | "Promise.allSettled")
            && arguments[0].is("ArrayExpression")
            && arguments[0]
                .nodes("elements")
                .into_iter()
                .any(|element| is_named(Some(element), name))
        {
            return true;
        }
        if matches!(called.as_str(), "Promise.resolve" | "Promise.reject") && arguments.len() == 1 {
            return is_named(Some(arguments[0]), name);
        }
    }
    is_named(Some(argument), name)
}

/// `isValueAwaitedInElements`.
fn awaited_in(name: &str, elements: &[Node]) -> bool {
    elements.iter().any(|element| {
        element.is("AwaitExpression") && is_named(element.node("argument"), name)
            || element.is("ArrayExpression") && awaited_in(name, &element.nodes("elements"))
    })
}

/// The calls of a chain from its outer end, as `isValueAwaitedInArguments` and `getLeftMostCallExpression` walk it:
/// through each call's callee and each member's object.
fn chain_calls(call: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut node = Some(call);
    while let Some(mut at) = node {
        if at.is("CallExpression") {
            found.push(at);
            let Some(callee) = at.node("callee") else { break };
            at = callee;
        }
        if !at.is("MemberExpression") {
            break;
        }
        node = at.node("object");
    }
    found
}

/// `isValueAwaitedOrReturned`: a statement after the value's name awaits or returns it before it is reassigned.
fn awaited_or_returned<'v>(identifier: Node<'v>, body: &[Node<'v>], calls: &mut Calls<'_, '_, 'v>) -> bool {
    let name = identifier.name().map(|name| name.into_owned()).unwrap_or_default();
    for statement in body.iter().filter(|statement| statement.start() > identifier.start()) {
        if statement.is("ReturnStatement") {
            return uses_value(*statement, &name);
        }
        if statement.is("BlockStatement") && awaited_or_returned(identifier, &statement.nodes("body"), calls) {
            return true;
        }
        let Some(expression) = statement
            .node("expression")
            .filter(|_| statement.is("ExpressionStatement"))
        else {
            continue;
        };
        if expression.is("CallExpression") && call_awaits(expression, &name, calls) {
            return true;
        }
        if expression.is("AwaitExpression") && uses_value(expression, &name) {
            return true;
        }
        if expression.is("AssignmentExpression") {
            let right = expression.node("right").map(|right| {
                if right.is("ChainExpression") {
                    right.node("expression").unwrap_or(right)
                } else {
                    right
                }
            });
            let chained = right.is_some_and(|right| {
                node_name(right).is_some_and(|called| called.starts_with(&format!("{name}."))) && is_chain_call(right)
            });
            if is_named(expression.node("left"), &name) && chained {
                continue;
            }
            break;
        }
    }
    false
}

/// A call statement that awaits the value in an argument of its chain, or an `expect(value).resolves`/`.rejects`.
fn call_awaits<'v>(expression: Node<'v>, name: &str, calls: &mut Calls<'_, '_, 'v>) -> bool {
    let chain = chain_calls(expression);
    if chain.iter().any(|call| awaited_in(name, &call.nodes("arguments"))) {
        return true;
    }
    let left_most = chain.last().copied().unwrap_or(expression);
    let first_is_value = left_most
        .nodes("arguments")
        .first()
        .is_some_and(|first| is_named(Some(*first), name));
    match calls.call(expression).as_deref() {
        Some(Parsed::Call(call)) if call.kind == Kind::Expect && first_is_value => call
            .members
            .iter()
            .any(|member| matches!(accessor(Some(*member)).as_deref(), Some("resolves" | "rejects"))),
        _ => false,
    }
}

/// `findFirstBlockBodyUp`.
fn block_body_up(node: Node) -> Vec<Node> {
    std::iter::once(node)
        .chain(node.ancestors())
        .find(|at| at.is("BlockStatement"))
        .map(|block| block.nodes("body"))
        .unwrap_or_default()
}

/// `isDirectlyWithinTestCaseCall`: the nearest enclosing function is the callback of a test.
fn directly_in_test<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) -> bool {
    let Some(function) = std::iter::once(node)
        .chain(node.ancestors())
        .find(|at| is_function_expression(*at))
    else {
        return false;
    };
    function
        .parent()
        .is_some_and(|call| call.is("CallExpression") && calls.is(call, &[Kind::Test]))
}

impl FloatingPromise {
    pub fn call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if takes_done(node, calls) {
            self.in_done_test = true;
            return;
        }
        if is_chain_call(node) {
            self.chains.push(false);
            return;
        }
        if let Some(innermost) = self.chains.last_mut()
            && calls.is(node, &[Kind::Expect])
        {
            *innermost = true;
        }
    }

    pub fn exit_call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        if self.in_done_test {
            if calls.is(node, &[Kind::Test]) {
                self.in_done_test = false;
            }
            return;
        }
        if !is_chain_call(node) || !self.chains.pop().unwrap_or(false) {
            return;
        }
        let Some(mut parent) = top_most_call(node).parent() else {
            return;
        };
        if parent.is("ChainExpression") {
            let Some(above) = parent.parent() else { return };
            parent = above;
        }
        if !directly_in_test(parent, calls) {
            return;
        }
        let kept = match parent.kind() {
            "VariableDeclarator" => match parent.node("id").filter(|id| id.is("Identifier")) {
                Some(id) => awaited_or_returned(id, &block_body_up(parent), calls),
                None => true,
            },
            "AssignmentExpression" => parent
                .node("left")
                .filter(|left| left.is("Identifier"))
                .is_some_and(|left| awaited_or_returned(left, &block_body_up(parent), calls)),
            "ExpressionStatement" => false,
            _ => true,
        };
        if !kept {
            let message =
                "This promise should either be returned or awaited to ensure the expects in its chain are called";
            found.push((RULE, Place::Range(parent.start(), parent.end()), message.to_string()));
        }
    }
}
