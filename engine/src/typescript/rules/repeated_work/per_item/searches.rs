//! `subtree-searches.mts` and `parent-steps.mts`: the name a loop climbs towards the root with, and the searches of
//! every child or the whole subtree of that name.
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::repeated_work::{code_nodes, plain};
use crate::typescript::rules::support::view::Node;

const SUBTREE_CALLS: &[&str] = &[
    "descendants",
    "findAll",
    "forEachChild",
    "getElementsByClassName",
    "getElementsByTagName",
    "querySelector",
    "querySelectorAll",
    "traverse",
];
const CHILD_LISTS: &[&str] = &["childNodes", "children"];
const CHILD_CALLS: &[&str] = &["getChildren"];
const ITERATIONS: &[&str] = &[
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "forEach",
    "includes",
    "indexOf",
    "map",
    "reduce",
    "some",
];
const PARENT_LINKS: &[&str] = &["parent", "parentElement", "parentNode", "parentPath"];
const PARENT_CALLS: &[&str] = &["getParent", "getParentNode"];

fn is_level(node: Node, name: &str) -> bool {
    let value = plain(node);
    value.is("Identifier") && value.name().as_deref() == Some(name)
}

fn named_member(node: Node, names: &[&str]) -> bool {
    names.contains(&member_name(node).unwrap_or_default().as_str())
}

fn child_list(node: Node, name: &str) -> bool {
    let value = plain(node);
    if value.is("MemberExpression") {
        return named_member(value, CHILD_LISTS) && value.node("object").is_some_and(|object| is_level(object, name));
    }
    let Some(callee) = value.node("callee").filter(|_| value.is("CallExpression")).map(plain) else {
        return false;
    };
    callee.is("MemberExpression")
        && named_member(callee, CHILD_CALLS)
        && callee.node("object").is_some_and(|object| is_level(object, name))
}

fn iterated_list(node: Node) -> Option<Node> {
    match node.kind() {
        "ForOfStatement" => return node.node("right"),
        "SpreadElement" => return node.node("argument"),
        "CallExpression" => {}
        _ => return None,
    }
    let callee = plain(node.node("callee")?);
    if !callee.is("MemberExpression") {
        return None;
    }
    let method = member_name(callee).unwrap_or_default();
    if method == "from" && callee.node("object").is_some_and(|object| is_level(object, "Array")) {
        return node.list("arguments").first().copied().flatten();
    }
    if ITERATIONS.contains(&method.as_str()) {
        callee.node("object")
    } else {
        None
    }
}

fn subtree_call(node: Node, name: &str) -> bool {
    let Some(callee) = node
        .node("callee")
        .filter(|_| node.is("CallExpression"))
        .map(plain)
        .filter(|callee| callee.is("MemberExpression"))
    else {
        return false;
    };
    let method = member_name(callee).unwrap_or_default();
    let first = node.list("arguments").first().copied().flatten();
    SUBTREE_CALLS.contains(&method.as_str())
        && (callee.node("object").is_some_and(|object| is_level(object, name))
            || (method == "forEachChild" && first.is_some_and(|first| is_level(first, name))))
}

/// `subtreeSearches`: the searches of the level's children or subtree under the body, in walk order.
pub fn subtree_searches<'v>(body: Node<'v>, name: &str) -> Vec<Node<'v>> {
    code_nodes(body)
        .into_iter()
        .filter(|node| subtree_call(*node, name) || iterated_list(*node).is_some_and(|list| child_list(list, name)))
        .collect()
}

/// `searchShown`: the list a loop or spread walks, or the search itself.
pub fn search_shown(node: Node) -> Node {
    if node.is("ForOfStatement") || node.is("SpreadElement") {
        iterated_list(node).unwrap_or(node)
    } else {
        node
    }
}

fn is_parent_of(value: Node, name: &str) -> bool {
    let step = plain(value);
    let call = step.is("CallExpression") && step.list("arguments").is_empty();
    let link = if call {
        step.node("callee").map(plain)
    } else {
        Some(step)
    };
    let Some(link) = link.filter(|link| link.is("MemberExpression")) else {
        return false;
    };
    let names = if link == step { PARENT_LINKS } else { PARENT_CALLS };
    link.node("object")
        .map(plain)
        .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some(name))
        && named_member(link, names)
}

fn parent_step(node: Option<Node>) -> Option<String> {
    let node = node?;
    let step = if node.is("ExpressionStatement") {
        node.node("expression")?
    } else {
        node
    };
    if !step.is("AssignmentExpression") || step.text("operator").as_deref() != Some("=") {
        return None;
    }
    let name = step
        .node("left")
        .filter(|left| left.is("Identifier"))?
        .name()?
        .into_owned();
    step.node("right")
        .is_some_and(|right| is_parent_of(right, &name))
        .then_some(name)
}

/// `climbingName`: the name a loop moves to its parent on every pass.
pub fn climbing_name(lp: Node) -> Option<String> {
    if lp.is("ForStatement") {
        return parent_step(lp.node("update"));
    }
    if !lp.is("WhileStatement") && !lp.is("DoWhileStatement") {
        return None;
    }
    let body = lp.node("body")?;
    let statements = if body.is("BlockStatement") {
        body.nodes("body")
    } else {
        vec![body]
    };
    statements
        .into_iter()
        .find_map(|statement| parent_step(Some(statement)))
}
