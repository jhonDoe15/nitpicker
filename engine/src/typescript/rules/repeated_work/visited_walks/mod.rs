//! `no-recursive-walk-per-visited-node`: a function that runs for every node of a tree and walks the whole subtree
//! under the node, or climbs every ancestor, again. Ported from `no-recursive-walk-per-visited-node.mts`.
pub mod sites;

use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_work::per_item::searches::climbing_name;
use crate::typescript::rules::support::nodes::{is_function, is_identifier};
use crate::typescript::rules::support::view::{Node, Value};
use sites::{
    Visited, called_name, callee_name, function_name, is_recursive, nodes_under, param_names, shown_name, stripped,
    visited_functions,
};
use std::collections::BTreeMap;

const RULE: &str = "no-recursive-walk-per-visited-node";
const PARENT_LINKS: &[&str] = &["parent", "parentElement", "parentNode", "parentPath"];
const PARENT_CALLS: &[&str] = &["getParent", "getParentNode"];
const MEMO_READS: &[&str] = &["get", "has"];
const EXITS: &[&str] = &["BreakStatement", "ReturnStatement", "ThrowStatement"];
const CLIMB: &str = "This loop climbs from the node to the root, and its function runs for every node of the tree, so \
                     every level \
                     repeats the climb of the levels above it: the cost grows with the square of the depth. Stop at \
                     the first \
                     ancestor that answers, pass the depth or the enclosing node down the walk, or keep the answer per \
                     node.";

fn member_of(node: Node, param: &str, names: &[&str]) -> bool {
    node.is("MemberExpression")
        && !node.flag("computed")
        && node.node("property").is_some_and(|property| {
            property.is("Identifier") && names.contains(&property.name().unwrap_or_default().as_ref())
        })
        && is_identifier(node.node("object"), param)
}

fn checks_parent(own: &[Node], param: &str) -> bool {
    own.iter().any(|node| {
        member_of(*node, param, PARENT_LINKS)
            || (node.is("CallExpression")
                && node
                    .node("callee")
                    .is_some_and(|callee| member_of(callee, param, PARENT_CALLS)))
    })
}

fn stops_descent(own: &[Node]) -> bool {
    own.iter().any(|node| {
        (node.is("ReturnStatement")
            && node
                .node("argument")
                .is_some_and(|argument| argument.is("Literal") && argument.get("value") == Value::Bool(false)))
            || (node.is("CallExpression") && callee_name(*node).as_deref() == Some("skip"))
    })
}

fn reads_memo(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| {
        node.is("CallExpression")
            && node.node("callee").is_some_and(|callee| callee.is("MemberExpression"))
            && !node.list("arguments").is_empty()
            && MEMO_READS.contains(&callee_name(*node).unwrap_or_default().as_str())
    })
}

fn passes_node(call: Node, param: &str) -> bool {
    call.list("arguments")
        .into_iter()
        .flatten()
        .map(stripped)
        .any(|argument| {
            is_identifier(Some(argument), param)
                || (argument.is("MemberExpression")
                    && !argument.flag("computed")
                    && is_identifier(argument.node("property"), "node")
                    && is_identifier(argument.node("object"), param))
        })
}

fn recursive_helpers<'v>(functions: &[Node<'v>]) -> BTreeMap<String, Node<'v>> {
    let mut by_name: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    for function in functions {
        if let Some(name) = function_name(*function) {
            by_name.entry(name).or_default().push(*function);
        }
    }
    by_name
        .into_iter()
        .filter_map(|(name, found)| {
            let [only] = found[..] else { return None };
            let params = param_names(only)?;
            let body = only.node("body")?;
            (is_recursive(only, &name, &params) && !reads_memo(&nodes_under(body, true))).then_some((name, only))
        })
        .collect()
}

fn walk_call<'v>(
    visited: &Visited<'v>,
    own: &[Node<'v>],
    helpers: &BTreeMap<String, Node<'v>>,
) -> Option<(Node<'v>, String)> {
    if checks_parent(own, &visited.param) || reads_memo(own) {
        return None;
    }
    own.iter()
        .filter(|node| node.is("CallExpression"))
        .filter_map(|node| {
            let name = called_name(*node)?;
            let helper = helpers.get(&name)?;
            (*helper != visited.function && passes_node(*node, &visited.param)).then_some((*node, name))
        })
        .min_by_key(|(node, _)| node.start())
}

fn climb_test(lp: Node, name: &str) -> bool {
    let Some(test) = lp.node("test") else { return false };
    if is_identifier(Some(test), name) {
        return true;
    }
    test.is("BinaryExpression")
        && matches!(test.text("operator").as_deref(), Some("!==" | "!="))
        && is_identifier(test.node("left"), name)
        && test.node("right").is_some_and(|right| {
            (right.is("Literal") && right.text("raw").as_deref() == Some("null"))
                || is_identifier(Some(right), "undefined")
        })
}

fn starts_at_node(own: &[Node], name: &str, param: &str) -> bool {
    name == param
        || own.iter().any(|node| {
            node.is("VariableDeclarator")
                && is_identifier(node.node("id"), name)
                && node.node("init").is_some_and(|init| {
                    nodes_under(init, true)
                        .into_iter()
                        .any(|inner| is_identifier(Some(inner), param))
                })
        })
}

fn climbs<'v>(own: &[Node<'v>], param: &str) -> Vec<Node<'v>> {
    own.iter()
        .copied()
        .filter(|node| {
            if !node.is("WhileStatement") && !node.is("ForStatement") {
                return false;
            }
            let Some(name) = climbing_name(*node) else { return false };
            climb_test(*node, &name)
                && starts_at_node(own, &name, param)
                && !node.node("body").is_some_and(|body| {
                    nodes_under(body, true)
                        .into_iter()
                        .any(|inner| EXITS.contains(&inner.kind()))
                })
        })
        .collect()
}

fn walk_message(helper: &str) -> String {
    format!(
        "This function runs for every node of the tree and calls `{helper}`, which walks the whole subtree under the \
         node again, so \
         every level repeats the work of the levels below it: the cost grows with the square of the depth and one deep \
         chain (a long \
         `a + b + c + ...`) can take minutes. Act only at the outermost node (check whether the parent is part of the \
         same chain), keep the answer per node in a map, or pass what the walk already knows down to the children."
    )
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let functions: Vec<Node> = view.nodes().filter(|node| is_function(*node)).collect();
    let helpers = recursive_helpers(&functions);
    let mut found = Vec::new();
    for visited in visited_functions(&functions) {
        let Some(body) = visited.function.node("body") else {
            continue;
        };
        let own = nodes_under(body, false);
        if stops_descent(&own) {
            continue;
        }
        if let Some((call, helper)) = walk_call(&visited, &own, &helpers) {
            found.push((call, walk_message(shown_name(&helper))));
        }
        found.extend(
            climbs(&own, &visited.param)
                .into_iter()
                .map(|lp| (lp, CLIMB.to_string())),
        );
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
