//! Whether a function has branches that do the same, start alike or end alike.
use super::names::{branch_key, local_names};
use crate::near::tree::{Tree, is_jump, make};
use std::collections::HashSet;
use std::sync::Arc;

fn own_key(body: &Tree) -> String {
    branch_key(body, &local_names(body))
}

fn only_statement(block: &Tree) -> Option<&Tree> {
    block
        .children
        .first()
        .filter(|_| block.is("block") && block.children.len() == 1)
}

fn else_if(node: &Tree) -> Option<&Tree> {
    only_statement(node.child(2)).filter(|only| only.is("if"))
}

fn if_arms(node: &Tree) -> Vec<&Tree> {
    let (mut arms, mut last) = (vec![node.child(1)], node);
    while let Some(next) = else_if(last) {
        arms.push(next.child(1));
        last = next;
    }
    arms.extend(Some(last.child(2)).filter(|otherwise| otherwise.is("block")));
    arms
}

fn switch_arms(node: &Tree) -> Vec<&Tree> {
    let parts = node.children.iter().skip(1);
    parts
        .filter(|part| matches!(part.value.as_deref(), Some("case" | "rule" | "else")))
        .filter_map(|part| part.children.last())
        .collect()
}

fn all_share(arms: &[&Tree], pick: fn(&[Tree]) -> Option<&Tree>) -> bool {
    let mut keys = arms.iter().map(|arm| {
        let statement = pick(&arm.children)?;
        let alone = Arc::new(make("block", vec![statement.clone()]));
        Some(branch_key(&alone, &local_names(arm)))
    });
    let first = keys.next().flatten();
    first.is_some() && keys.all(|key| key == first)
}

fn arms_repeat(arms: &[&Tree]) -> bool {
    if arms.len() < 2 {
        return false;
    }
    let mut seen = HashSet::new();
    arms.iter().any(|arm| !seen.insert(own_key(arm)))
        || (arms.iter().all(|arm| arm.is("block"))
            && (all_share(arms, <[Tree]>::first) || all_share(arms, <[Tree]>::last)))
}

fn guard_body(statement: &Tree) -> Option<&Tree> {
    let is_guard = statement.is("if") && statement.child(2).is("none");
    is_guard
        .then(|| statement.child(1))
        .filter(|body| body.is("block") && is_jump(body.children.last()))
}

fn guards_repeat(statements: &[Tree]) -> bool {
    statements.windows(2).any(|pair| {
        let bodies = guard_body(&pair[0]).zip(guard_body(&pair[1]));
        bodies.is_some_and(|(first, second)| own_key(first) == own_key(second))
    })
}

fn nested_repeats(outer: &Tree) -> bool {
    let has_else = |node: &Tree| node.is("if") && node.child(2).is("block");
    let inner = only_statement(outer.child(1)).filter(|inner| has_else(outer) && has_else(inner));
    inner.is_some_and(|inner| {
        let shared = own_key(outer.child(2));
        own_key(inner.child(2)) == shared || own_key(inner.child(1)) == shared
    })
}

fn is_switch(node: &Tree) -> bool {
    (node.is("statement") || node.is("expression"))
        && matches!(node.value.as_deref(), Some("switch" | "when" | "select"))
}

fn repeats(node: &Tree, continues: bool) -> bool {
    match &*node.kind {
        "if" => (!continues && arms_repeat(&if_arms(node))) || nested_repeats(node),
        "conditional" => arms_repeat(&[node.child(1), node.child(2)]),
        "block" => guards_repeat(&node.children),
        _ => is_switch(node) && arms_repeat(&switch_arms(node)),
    }
}

fn search(node: &Tree, continues: bool) -> bool {
    let next = node.is("if").then(|| else_if(node)).flatten();
    repeats(node, continues)
        || node.children.iter().enumerate().any(|(at, child)| match next {
            Some(only) if at == 2 => repeats(child, false) || search(only, true),
            _ => search(child, false),
        })
}

pub fn may_repeat(function: &Tree) -> bool {
    search(function, false)
}
