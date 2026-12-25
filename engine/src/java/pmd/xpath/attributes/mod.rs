pub mod defaults;

use super::parse::{Axis, Expr, Key, Sets, Test};
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

const NUMBER_OF_A_FUNCTION_ROW: &str = "nr";

type Nodes = Option<BTreeSet<String>>;
type Judge<'a> = &'a dyn Fn(&str, &Nodes) -> Result<(), String>;

type ByNode = HashMap<&'static str, BTreeSet<&'static str>>;

struct Table {
    nodes: ByNode,
    unrecorded: ByNode,
    any: BTreeSet<&'static str>,
}

fn by_node(lines: &'static str) -> ByNode {
    lines
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(node, attributes)| (node, attributes.split(' ').collect()))
        .collect()
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let nodes = by_node(include_str!("pmd-attributes.txt"));
        let any = nodes.values().flatten().copied().collect();
        Table {
            nodes,
            unrecorded: by_node(include_str!("unrecorded.txt")),
            any,
        }
    })
}

pub fn pmd_has(node: &str, attribute: &str) -> bool {
    table().nodes.get(node).is_some_and(|known| known.contains(attribute))
}

pub fn pmd_lacks(node: &str, attribute: &str) -> bool {
    table().nodes.contains_key(node) && !pmd_has(node, attribute)
}

pub fn listed_as_unrecorded(node: &str, attribute: &str) -> bool {
    table()
        .unrecorded
        .get(node)
        .is_some_and(|missing| missing.contains(attribute))
}

fn engine_records(node: &str, attribute: &str) -> bool {
    pmd_has(node, attribute) && !listed_as_unrecorded(node, attribute)
}

pub fn check(query: &Expr) -> Result<(), String> {
    walk(query, &None, &known).map(|_| ())
}

pub fn unrecorded(query: &Expr) -> Option<String> {
    walk(query, &None, &recorded).err()
}

pub fn may_reach_unrecorded(query: &Expr) -> bool {
    walk(query, &None, &anywhere).is_err()
}

fn anywhere(attribute: &str, focus: &Nodes) -> Result<(), String> {
    let missed = |node: &str| listed_as_unrecorded(node, attribute);
    match named(focus).map_or_else(
        || table().nodes.keys().any(|node| missed(node)),
        |nodes| nodes.iter().any(|node| missed(node)),
    ) {
        true => Err(String::new()),
        false => Ok(()),
    }
}

fn known(attribute: &str, focus: &Nodes) -> Result<(), String> {
    let table = table();
    match named(focus) {
        Some(nodes) if !nodes.iter().any(|node| pmd_has(node, attribute)) => {
            Err(format!("PMD has no attribute @{attribute} on {}", listed(nodes)))
        }
        None if attribute != NUMBER_OF_A_FUNCTION_ROW && !table.any.contains(attribute) => {
            Err(format!("PMD has no attribute @{attribute} on any node"))
        }
        _ => Ok(()),
    }
}

fn recorded(attribute: &str, focus: &Nodes) -> Result<(), String> {
    let table = table();
    match named(focus) {
        Some(nodes) if !nodes.iter().any(|node| engine_records(node, attribute)) => {
            Err(format!("@{attribute} on {}", listed(nodes)))
        }
        None if table.any.contains(attribute) && !table.nodes.keys().any(|node| engine_records(node, attribute)) => {
            Err(format!("@{attribute}"))
        }
        _ => Ok(()),
    }
}

fn named(focus: &Nodes) -> Option<&BTreeSet<String>> {
    focus
        .as_ref()
        .filter(|nodes| nodes.iter().all(|node| table().nodes.contains_key(node.as_str())))
}

fn listed(nodes: &BTreeSet<String>) -> String {
    nodes.iter().map(String::as_str).collect::<Vec<_>>().join(" or ")
}

fn either(left: Nodes, right: Nodes) -> Nodes {
    Some(left?.into_iter().chain(right?).collect())
}

fn each<'a>(parts: impl IntoIterator<Item = &'a Expr>, focus: &Nodes, judge: Judge) -> Result<Nodes, String> {
    for part in parts {
        walk(part, focus, judge)?;
    }
    Ok(None)
}

fn walk(expr: &Expr, focus: &Nodes, judge: Judge) -> Result<Nodes, String> {
    match expr {
        Expr::Context => Ok(focus.clone()),
        Expr::Step(Axis::Attribute, test, predicates) => {
            if let Test::Named(name) = test {
                judge(name, focus)?;
            }
            each(predicates.iter(), &None, judge)
        }
        Expr::Step(axis, test, predicates) => {
            let reached = match test {
                Test::Named(name) => Some(BTreeSet::from([name.to_string()])),
                _ if *axis == Axis::Own => focus.clone(),
                _ => None,
            };
            each(predicates.iter(), &reached, judge)?;
            Ok(reached)
        }
        Expr::Path(base, step) | Expr::Each(base, step) => walk(step, &walk(base, focus, judge)?, judge),
        Expr::Filter(base, predicate) => {
            let reached = walk(base, focus, judge)?;
            walk(predicate, &reached, judge)?;
            Ok(reached)
        }
        Expr::Sets(kind, left, right) => {
            let (left, right) = (walk(left, focus, judge)?, walk(right, focus, judge)?);
            Ok(if *kind == Sets::Union {
                either(left, right)
            } else {
                left
            })
        }
        Expr::If(condition, then, otherwise) => {
            walk(condition, focus, judge)?;
            Ok(either(walk(then, focus, judge)?, walk(otherwise, focus, judge)?))
        }
        Expr::Inline(lambda) => walk(&lambda.body, &None, judge).map(|_| None),
        Expr::Sequence(parts) | Expr::Array(parts) | Expr::Call(_, parts) => each(parts, focus, judge),
        Expr::Dynamic(function, arguments) => each(std::iter::once(&**function).chain(arguments), focus, judge),
        Expr::Map(entries) => each(entries.iter().flat_map(|(key, value)| [key, value]), focus, judge),
        Expr::Lookup(base, Key::Computed(key)) => each([&**base, &**key], focus, judge),
        Expr::Lookup(base, _) => each([&**base], focus, judge),
        Expr::OwnLookup(Key::Computed(key)) => each([&**key], focus, judge),
        Expr::For(_, first, second) | Expr::Quantified(_, _, first, second) => {
            each([&**first, &**second], focus, judge)
        }
        Expr::Let(_, value, body, _) => {
            walk(value, focus, judge)?;
            walk(body, focus, judge)
        }
        Expr::Or(left, right)
        | Expr::And(left, right)
        | Expr::General(_, left, right)
        | Expr::Single(_, left, right)
        | Expr::Nodes(_, left, right)
        | Expr::Concat(left, right)
        | Expr::Range(left, right)
        | Expr::Math(_, left, right) => each([&**left, &**right], focus, judge),
        Expr::Negate(inner) => each([&**inner], focus, judge),
        Expr::Whole(_)
        | Expr::Real(_)
        | Expr::Text(_)
        | Expr::Fixed(_)
        | Expr::Variable(_)
        | Expr::Root
        | Expr::Reference(..)
        | Expr::OwnLookup(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests;
