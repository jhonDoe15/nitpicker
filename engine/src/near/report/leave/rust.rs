//! Rust pairs that no shared function can replace: they forward, convert between other types, or read other tables.
mod tables;

use super::Match;
use crate::near::tree::{Node, Tree, none};
use crate::near::walk::nodes;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

static CONVERTERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Ok|Some|(?:[A-Za-z0-9_]+::)*[A-Za-z0-9_]+::(?:from|new|try_from))$").expect("pattern")
});

fn passed_through(value: Option<&str>) -> bool {
    matches!(value, Some("?" | "await" | "&" | "&mut" | "*"))
}

fn parts_of(node: &Tree, structs: bool) -> Option<Vec<&Tree>> {
    if structs && is_struct(node) {
        return Some(
            node.children
                .iter()
                .skip(1)
                .flat_map(|list| &list.children)
                .filter_map(|field| field.children.last())
                .collect(),
        );
    }
    match &*node.kind {
        "name" | "literal" | "this" => Some(Vec::new()),
        "member" => Some(node.children.iter().collect()),
        "unary" if passed_through(node.value.as_deref()) => Some(node.children.iter().collect()),
        "call" => {
            let (callee, given) = node.children.split_first()?;
            if callee.is("member") {
                let free = |node: &Tree| node.is("name") && !node.is_bound();
                return given.iter().all(free).then(|| callee.children.iter().collect());
            }
            let converts = given.is_empty() || CONVERTERS.is_match(callee.value.as_deref().unwrap_or("undefined"));
            (callee.is("name") && converts).then(|| given.iter().collect())
        }
        _ => None,
    }
}

fn only_reads<'t>(mut pending: Vec<&'t Tree>, structs: bool) -> bool {
    while let Some(node) = pending.pop() {
        match parts_of(node, structs) {
            Some(parts) => pending.extend(parts),
            None => return false,
        }
    }
    true
}

fn is_struct(node: &Node) -> bool {
    node.is("expression") && node.value_is("struct_expression")
}

fn unwrapped(mut node: &Tree) -> &Tree {
    loop {
        let first = node.children.first();
        let inside = if node.is("unary") && passed_through(node.value.as_deref()) {
            first
        } else if node.is("call")
            && first.is_some_and(|callee| callee.is("name") && matches!(callee.value.as_deref(), Some("Ok" | "Some")))
        {
            node.children.get(1)
        } else {
            None
        };
        match inside {
            Some(inside) => node = inside,
            None => return node,
        }
    }
}

fn is_plain(tree: &Tree) -> bool {
    let empty = none();
    let statement = tree
        .children
        .get(2)
        .filter(|block| block.is("block") && block.children.len() == 1)
        .map(|block| &block.children[0])
        .filter(|statement| statement.is("return") || statement.is("evaluate"));
    let result = unwrapped(
        statement
            .and_then(|statement| statement.children.first())
            .unwrap_or(&empty),
    );
    let forwards = result.is("call")
        && result.children.split_first().is_some_and(|(callee, given)| {
            let mut read: Vec<&Tree> = given.iter().collect();
            if callee.is("member") {
                read.push(callee);
            }
            only_reads(read, false)
        });
    if forwards {
        return true;
    }
    let read: HashSet<Option<&str>> = nodes(result)
        .into_iter()
        .filter(|node| node.is_bound() || node.is("this"))
        .map(|node| node.value.as_deref())
        .collect();
    is_struct(result) && only_reads(vec![result], true) && read.len() == 1
}

fn converts_other_types(found: &Match) -> bool {
    let [Some(left), Some(right)] = found.pair.map(|side| side.unit.converts.as_ref()) else {
        return false;
    };
    !left.from.same(&right.from) || ((left.foreign || right.foreign) && !left.to.same(&right.to))
}

pub(super) fn is_separate(found: &Match) -> bool {
    found.pair.iter().all(|side| side.unit.file.ends_with(".rs"))
        && (found.pair.iter().all(|side| is_plain(&side.unit.tree))
            || converts_other_types(found)
            || tables::differ(found))
}
