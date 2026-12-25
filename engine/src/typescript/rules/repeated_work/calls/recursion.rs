//! `repeated-recursion.mts`: a recursive function that calls itself twice with the same arguments on one path.
use super::{Tokens, is_settled, is_verb};
use crate::typescript::rules::repeated_runs::{is_function, outer_of, some_node};
use crate::typescript::rules::repeated_work::{code_nodes, first_def, plain, reads_memo};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const DISCARDED: &[&str] = &["ExpressionStatement", "SequenceExpression"];

fn function_name(function: Node) -> Option<Node> {
    if let Some(id) = function.node("id") {
        return Some(id);
    }
    let declarator = outer_of(function)
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

fn branch_path(call: Node, function: Node) -> String {
    let mut parts = Vec::new();
    let mut child = call;
    for ancestor in call.ancestors() {
        if ancestor == function {
            break;
        }
        let branching = match ancestor.kind() {
            "IfStatement" | "ConditionalExpression" => ancestor.node("test") != Some(child),
            "LogicalExpression" => ancestor.node("right") == Some(child),
            "SwitchCase" | "CatchClause" => true,
            _ => false,
        };
        if branching {
            parts.push(format!("{}:{}", ancestor.start(), child.start()));
        }
        child = ancestor;
    }
    parts.join("|")
}

fn inside(node: Node, function: Node) -> bool {
    node.ancestors().any(|ancestor| ancestor == function)
}

fn written_in(scopes: &Scopes, argument: Node, function: Node) -> bool {
    some_node(argument, &mut |node| {
        if !node.is("Identifier") {
            return false;
        }
        let Some(symbol) = variable_of(scopes, node) else {
            return false;
        };
        let names: Vec<Node> = scopes.defs(symbol).iter().map(|definition| definition.name).collect();
        scopes.references(symbol).iter().any(|reference| {
            reference.write && !names.contains(&reference.identifier) && inside(reference.identifier, function)
        })
    })
}

fn writes_outside(scopes: &Scopes, target: Node, function: Node) -> bool {
    let value = plain(target);
    if !value.is("Identifier") {
        return true;
    }
    first_def(scopes, value).is_none_or(|definition| !inside(definition.name, function))
}

fn shares_state(scopes: &Scopes, function: Node) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    some_node(body, &mut |node| match node.kind() {
        "AssignmentExpression" => node
            .node("left")
            .is_some_and(|left| writes_outside(scopes, left, function)),
        "UpdateExpression" => node
            .node("argument")
            .is_some_and(|argument| writes_outside(scopes, argument, function)),
        "CallExpression" => {
            let callee = node
                .node("callee")
                .map(plain)
                .filter(|callee| callee.is("MemberExpression"));
            let property = callee
                .and_then(|callee| callee.node("property"))
                .filter(|property| property.is("Identifier"));
            property.is_some_and(|property| is_verb(&property.name().unwrap_or_default()))
        }
        _ => false,
    })
}

fn argument_names(call: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    for argument in call.nodes("arguments") {
        some_node(argument, &mut |node| {
            if node.is("Identifier") {
                names.insert(node.name().unwrap_or_default().into_owned());
            }
            false
        });
    }
    names
}

fn self_calls<'v>(function: Node<'v>, body: Node<'v>, name: &str) -> Vec<Node<'v>> {
    code_nodes(body)
        .into_iter()
        .filter(|node| {
            let callee = node.node("callee").map(plain).filter(|_| node.is("CallExpression"));
            callee.is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some(name))
                && node.ancestors().find(|ancestor| is_function(*ancestor)) == Some(function)
                && !outer_of(*node)
                    .parent()
                    .is_some_and(|parent| DISCARDED.contains(&parent.kind()))
        })
        .collect()
}

fn is_memoized(body: Node, names: &HashSet<String>) -> bool {
    reads_memo(body, &mut |argument| {
        some_node(argument, &mut |child| {
            child.is("Identifier") && names.contains(child.name().unwrap_or_default().as_ref())
        })
    })
}

/// `repeatedRecursion`: two calls of the function to itself with the same arguments on the same branch path.
pub fn repeated_recursion<'s>(
    scopes: &Scopes<'_, 's>,
    tokens: &Tokens,
    function: Node<'s>,
) -> Option<(Node<'s>, Node<'s>)> {
    let name = function_name(function)?;
    let body = function.node("body")?;
    if shares_state(scopes, function) {
        return None;
    }
    let name = name.name()?;
    let calls: Vec<Node> = self_calls(function, body, &name)
        .into_iter()
        .filter(|call| {
            let arguments = call.nodes("arguments");
            !arguments.is_empty()
                && arguments
                    .iter()
                    .all(|argument| is_settled(*argument) && !written_in(scopes, *argument, function))
        })
        .collect();
    for (index, first) in calls.iter().enumerate() {
        let path = branch_path(*first, function);
        let second = calls[index + 1..]
            .iter()
            .find(|call| tokens.same(*first, **call) && branch_path(**call, function) == path);
        if let Some(second) = second {
            if !is_memoized(body, &argument_names(*first)) {
                return Some((*first, *second));
            }
        }
    }
    None
}
