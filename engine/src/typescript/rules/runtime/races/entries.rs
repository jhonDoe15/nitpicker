//! `race-operations.mts`: the operations a `Promise.race` list holds, through chains, conditionals, executors and
//! `Promise.resolve` wrappers.
use super::syntax::{global_member_call, is_promise_construction, own_nodes_in};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::handlers::walk::chain_of;
use crate::typescript::rules::security_values::{is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::timeouts::config::constant_of;

const CHAIN_METHODS: [&str; 3] = ["then", "catch", "finally"];
const COMBINATORS: [&str; 4] = ["all", "allSettled", "race", "any"];
const SETTLED: [&str; 2] = ["resolve", "reject"];
const MAX_DEPTH: usize = 4;

fn chain_inner(call: Node) -> Option<Node> {
    let callee = unwrapped(call.node("callee")?);
    (callee.is("MemberExpression") && member_name(callee).is_some_and(|name| CHAIN_METHODS.contains(&name.as_str())))
        .then(|| callee.node("object").map(unwrapped))
        .flatten()
}

fn links_of(call: Node) -> Vec<Node> {
    let mut chain = vec![call];
    let mut index = 0;
    while index < chain.len() {
        if let Some(inner) = chain_inner(chain[index]).filter(|inner| inner.is("CallExpression")) {
            chain.push(inner);
        }
        index += 1;
    }
    chain
}

fn root_call(call: Node) -> Node {
    links_of(call).last().copied().unwrap_or(call)
}

/// `combinedEntries`: the elements of the array a combinator call takes.
pub fn combined_entries<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Vec<Node<'v>> {
    let list = constant_of(env.scopes, call.list("arguments").first().copied().flatten())
        .filter(|list| list.is("ArrayExpression"));
    let elements = list.map(|list| list.nodes("elements")).unwrap_or_default();
    elements
        .into_iter()
        .filter(|element| !element.is("SpreadElement"))
        .collect()
}

/// `returnedValues`: what a function returns.
pub fn returned_values(function: Node) -> Vec<Node> {
    if !is_function_node(function) {
        return Vec::new();
    }
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    own_nodes_in(body)
        .into_iter()
        .filter(|node| node.is("ReturnStatement"))
        .filter_map(|node| node.node("argument"))
        .collect()
}

fn executor_statements(function: Option<Node>) -> Vec<Node> {
    let Some(function) = function.filter(|function| is_function_node(*function)) else {
        return Vec::new();
    };
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    body.nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ExpressionStatement"))
        .filter_map(|statement| statement.node("expression"))
        .collect()
}

fn chained_entries<'v>(env: Env<'_, '_, 'v>, target: Node<'v>) -> Option<Vec<Node<'v>>> {
    let chain = links_of(target);
    let root = chain.last().copied().unwrap_or(target);
    if COMBINATORS
        .iter()
        .any(|name| global_member_call(env, Some(root), &format!("Promise.{name}")))
    {
        return Some(combined_entries(env, root));
    }
    if SETTLED
        .iter()
        .any(|name| global_member_call(env, Some(root), &format!("Promise.{name}")))
    {
        let links = &chain[..chain.len() - 1];
        return Some(
            links
                .iter()
                .flat_map(|link| link.nodes("arguments"))
                .flat_map(|argument| returned_values(unwrapped(argument)))
                .collect(),
        );
    }
    None
}

fn inner_entries<'v>(env: Env<'_, '_, 'v>, target: Node<'v>) -> Option<Vec<Node<'v>>> {
    if target.is("ConditionalExpression") {
        return Some(
            target
                .node("consequent")
                .into_iter()
                .chain(target.node("alternate"))
                .collect(),
        );
    }
    if target.is("NewExpression") && is_promise_construction(env, Some(target)) {
        return Some(executor_statements(
            target.list("arguments").first().copied().flatten().map(unwrapped),
        ));
    }
    if target.is("CallExpression") {
        chained_entries(env, target)
    } else {
        None
    }
}

/// `operationsIn`: the calls an entry of the race list starts.
pub fn operations_in<'v>(env: Env<'_, '_, 'v>, entry: Node<'v>) -> Vec<Node<'v>> {
    let mut pending = vec![(entry, 0usize)];
    let mut found = Vec::new();
    let mut index = 0;
    while index < pending.len() {
        let (node, depth) = pending[index];
        index += 1;
        let Some(target) = constant_of(env.scopes, Some(node)) else {
            continue;
        };
        let inner = if depth > MAX_DEPTH {
            Some(Vec::new())
        } else {
            inner_entries(env, target)
        };
        match inner {
            Some(inner) => pending.extend(inner.into_iter().map(|child| (child, depth + 1))),
            None if target.is("CallExpression") => found.push(root_call(target)),
            None => {}
        }
    }
    found
}

fn chained_call(node: Node) -> Option<Node> {
    let member = node
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(node))?;
    let chained = member_name(member).is_some_and(|name| CHAIN_METHODS.contains(&name.as_str()));
    member
        .parent()
        .filter(|call| chained && call.is("CallExpression") && call.node("callee") == Some(member))
}

/// `settlementChain`: the `then`, `catch` and `finally` calls chained after a call.
pub fn settlement_chain(node: Node) -> Vec<Node> {
    chain_of(Some(node), chained_call).into_iter().skip(1).collect()
}
