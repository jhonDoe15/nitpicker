//! `walk-up-searches` of the preset: whether code climbs the folder tree, in the lookup's function or any function
//! that calls it.

use crate::typescript::rules::support::nodes::{enclosing_function, name_or_empty};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static WALKING_CALLEE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:dirname|up|escalade|pkgUp)$|ancestor|nearest|covering|upward|walkUp|findUp|parentDirector")
        .expect("pattern")
});

/// `functionBinding`: the name a function is declared or assigned as.
pub fn function_binding(function: Node) -> Option<String> {
    if function.is("FunctionDeclaration") {
        return function
            .node("id")
            .and_then(|id| id.name())
            .map(|name| name.into_owned());
    }
    let parent = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    parent
        .node("id")
        .filter(|id| id.is("Identifier"))
        .and_then(|id| id.name())
        .map(|name| name.into_owned())
}

pub fn every_node(root: Node) -> impl Iterator<Item = Node> {
    std::iter::once(root).chain(root.subtree())
}

fn callee_identifier(callee: Node) -> String {
    if callee.is("MemberExpression") {
        name_or_empty(callee.node("property"))
    } else {
        name_or_empty(Some(callee))
    }
}

pub fn walks_up(scope: Node) -> bool {
    every_node(scope).any(|node| {
        (node.is("CallExpression")
            && node
                .node("callee")
                .is_some_and(|callee| WALKING_CALLEE.is_match(&callee_identifier(callee))))
            || (node.is("Literal") && node.text("value").as_deref() == Some(".."))
    })
}

fn outermost_function(node: Node) -> Option<Node> {
    let mut found = enclosing_function(node)?;
    while let Some(outer) = enclosing_function(found) {
        found = outer;
    }
    Some(found)
}

fn callers_of<'v>(program: Node<'v>, function: Node<'v>) -> Vec<Node<'v>> {
    let Some(called) = function_binding(function) else {
        return Vec::new();
    };
    let calls = every_node(program).filter(|node| {
        node.is("CallExpression")
            && node.node("callee").and_then(|callee| callee.name()).as_deref() == Some(called.as_str())
    });
    calls
        .filter_map(outermost_function)
        .filter(|caller| *caller != function)
        .collect()
}

pub fn searches_parents(program: Node, lookup: Node) -> bool {
    let Some(start) = outermost_function(lookup) else {
        return walks_up(program);
    };
    let mut queue = vec![start];
    let mut index = 0;
    while index < queue.len() {
        let function = queue[index];
        index += 1;
        if walks_up(function) {
            return true;
        }
        for caller in callers_of(program, function) {
            if !queue.contains(&caller) {
                queue.push(caller);
            }
        }
    }
    false
}
