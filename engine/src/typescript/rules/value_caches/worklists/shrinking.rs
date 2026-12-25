//! `no-shrinking-worklist-join`: a worklist pass that joins into a stored state while the transfer can take facts
//! back. Ported from `no-shrinking-worklist-join.mts`.
use super::file_calls::{called_key, enclosing_owner, file_functions};
use super::loops::{Worklist, is_loop, method_call, worklist_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const RULE: &str = "no-shrinking-worklist-join";
const MESSAGE: &str = "This worklist pass joins each block's output into the stored input of its successor, but the transfer removes facts depending on the facts it was given. A join never takes back what an earlier pass sent along the same edge, so the successor keeps an old, stronger fact after the loop comes round with a weaker one, and the pass reports results that are not true. Store the last output per edge and recompute a block's input from all of them whenever one changes, or make the transfer only add facts.";
const JOIN_NAMES: [&str; 5] = ["join", "merge", "union", "meet", "widen"];
const REMOVALS: [&str; 3] = ["delete", "clear", "splice"];

struct Join<'v> {
    call: Node<'v>,
    state: String,
}

struct Scope<'v> {
    body: Node<'v>,
    sources: HashSet<String>,
}

fn is_join_name(name: &str) -> bool {
    JOIN_NAMES
        .iter()
        .any(|word| name.len() >= word.len() && name.as_bytes()[..word.len()].eq_ignore_ascii_case(word.as_bytes()))
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") {
        name_of(callee.node("property"))
    } else {
        name_of(Some(callee))
    }
}

fn member_name(node: Node) -> Option<String> {
    if node.is("MemberExpression") && node.node("object").is_some_and(|object| object.is("ThisExpression")) {
        name_of(node.node("property"))
    } else {
        name_of(Some(node))
    }
}

fn state_of(node: Node, key: &str) -> Option<String> {
    if node.is("MemberExpression") && node.flag("computed") {
        return if name_of(node.node("property")).as_deref() == Some(key) {
            node.node("object").and_then(member_name)
        } else {
            None
        };
    }
    let call = method_call(node)?;
    let first = node.list("arguments").first().copied().flatten();
    (call.method == "get" && node.is("CallExpression") && name_of(first).as_deref() == Some(key))
        .then_some(call.receiver)
}

fn join_at<'v>(node: Node<'v>, key: &str) -> Option<Join<'v>> {
    if !node.is("CallExpression") || !is_join_name(&callee_name(node).unwrap_or_default()) {
        return None;
    }
    let mut parts = Vec::new();
    for part in node.nodes("arguments").into_iter().chain(node.node("callee")) {
        parts.push(part);
        if part.is("MemberExpression") {
            parts.extend(part.node("object"));
        }
    }
    let state = parts.into_iter().find_map(|part| state_of(part, key))?;
    Some(Join { call: node, state })
}

fn guarding_if<'v>(push: Node<'v>, loop_node: Node<'v>) -> Option<Node<'v>> {
    let mut previous = push;
    for node in push.ancestors().take_while(|node| *node != loop_node) {
        if node.is("IfStatement") && node.node("consequent") == Some(previous) {
            return Some(node);
        }
        previous = node;
    }
    None
}

fn joins<'v>(worklist: &Worklist<'v>) -> Vec<Join<'v>> {
    worklist
        .pushes
        .iter()
        .filter_map(|push| {
            let key = name_of(push.list("arguments").first().copied().flatten())?;
            let branch = guarding_if(*push, worklist.loop_node)?;
            branch
                .node("test")?
                .descendants()
                .into_iter()
                .find_map(|node| join_at(node, &key))
        })
        .collect()
}

fn mentions(descendants_of: &[Node], names: &HashSet<String>) -> bool {
    descendants_of
        .iter()
        .any(|part| names.contains(&member_name(*part).unwrap_or_default()))
}

fn copies(scope: &Scope, body: &[Node]) -> HashSet<String> {
    body.iter()
        .filter(|node| node.is("VariableDeclarator"))
        .filter_map(|node| {
            let init = node.node("init")?;
            if mentions(&init.descendants(), &scope.sources) {
                name_of(node.node("id"))
            } else {
                None
            }
        })
        .collect()
}

fn bound_iterable<'v>(argument: Node<'v>, body: &[Node<'v>]) -> Option<Node<'v>> {
    let name = name_of(Some(argument))?;
    body.iter()
        .find(|node| {
            node.is("ForOfStatement")
                && node.node("left").is_some_and(|left| {
                    left.descendants()
                        .into_iter()
                        .any(|part| name_of(Some(part)).as_deref() == Some(name.as_str()))
                })
        })
        .and_then(|node| node.node("right"))
}

fn depends_on_facts(argument: Option<Node>, body: &[Node], facts: &HashSet<String>) -> bool {
    let Some(argument) = argument else { return true };
    mentions(&argument.descendants(), facts)
        || bound_iterable(argument, body).is_some_and(|iterable| mentions(&iterable.descendants(), facts))
}

fn removes_facts(scope: &Scope) -> bool {
    let body = scope.body.descendants();
    let copied = copies(scope, &body);
    let facts: HashSet<String> = copied.iter().chain(scope.sources.iter()).cloned().collect();
    body.iter().any(|node| {
        if node.is("UnaryExpression") && node.text("operator").as_deref() == Some("delete") {
            let target = node.node("argument");
            return target.is_some_and(|target| {
                target.is("MemberExpression")
                    && copied.contains(&target.node("object").and_then(member_name).unwrap_or_default())
                    && depends_on_facts(target.node("property"), &body, &facts)
            });
        }
        let Some(call) = method_call(*node) else { return false };
        node.is("CallExpression")
            && REMOVALS.contains(&call.method.as_str())
            && copied.contains(&call.receiver)
            && depends_on_facts(node.list("arguments").first().copied().flatten(), &body, &facts)
    })
}

fn state_params(call: Node, function: Node, state: &str) -> HashSet<String> {
    let mut names = HashSet::from([state.to_string()]);
    let arguments = call.list("arguments");
    for (index, param) in function.nodes("params").into_iter().enumerate() {
        let argument = arguments.get(index).copied().flatten();
        let name = name_of(Some(param));
        if let (Some(argument), Some(name)) = (argument, name)
            && mentions(&argument.descendants(), &names)
        {
            names.insert(name);
        }
    }
    names
}

fn transfer_removes(
    worklist: &Worklist,
    state: &str,
    functions: &std::collections::HashMap<super::file_calls::Key, Node>,
) -> bool {
    let Some(body) = worklist.loop_node.node("body") else {
        return false;
    };
    let owner = enclosing_owner(worklist.loop_node);
    let mut scopes = vec![Scope {
        body,
        sources: HashSet::from([state.to_string()]),
    }];
    for node in body.descendants() {
        let function = (node.is("CallExpression"))
            .then(|| called_key(node, owner))
            .flatten()
            .and_then(|key| functions.get(&key));
        if let Some(function) = function {
            scopes.push(Scope {
                body: *function,
                sources: state_params(node, *function, state),
            });
        }
    }
    scopes.iter().any(removes_facts)
}

pub fn no_shrinking_worklist_join(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let loops: Vec<Worklist> = view
        .nodes()
        .filter(|node| is_loop(*node))
        .filter_map(worklist_of)
        .collect();
    let functions = file_functions(view.program());
    let mut found = Vec::new();
    for worklist in &loops {
        for join in joins(worklist) {
            if transfer_removes(worklist, &join.state, &functions) {
                found.push(join.call);
            }
        }
    }
    for call in found {
        context.report_range(RULE, call.start(), Some(call.end()), MESSAGE.to_string());
    }
}
