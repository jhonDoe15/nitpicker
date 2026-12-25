use super::parse::{Axis, Expr, Key, Sets, Test};
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

const NUMBER_OF_A_FUNCTION_ROW: &str = "nr";

type Nodes = Option<BTreeSet<String>>;

struct Table {
    nodes: HashMap<&'static str, BTreeSet<&'static str>>,
    any: BTreeSet<&'static str>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let nodes: HashMap<_, BTreeSet<_>> = include_str!("pmd-attributes.txt")
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(node, attributes)| (node, attributes.split(' ').collect()))
            .collect();
        let any = nodes.values().flatten().copied().collect();
        Table { nodes, any }
    })
}

pub fn pmd_has(node: &str, attribute: &str) -> bool {
    table().nodes.get(node).is_some_and(|known| known.contains(attribute))
}

pub fn check(query: &Expr) -> Result<(), String> {
    walk(query, &None).map(|_| ())
}

fn known(attribute: &str, focus: &Nodes) -> Result<(), String> {
    let table = table();
    let nodes = focus.as_ref().filter(|nodes| nodes.iter().all(|node| table.nodes.contains_key(node.as_str())));
    match nodes {
        Some(nodes) if !nodes.iter().any(|node| pmd_has(node, attribute)) => {
            let nodes: Vec<&str> = nodes.iter().map(String::as_str).collect();
            Err(format!("PMD has no attribute @{attribute} on {}", nodes.join(" or ")))
        }
        None if attribute != NUMBER_OF_A_FUNCTION_ROW && !table.any.contains(attribute) => {
            Err(format!("PMD has no attribute @{attribute} on any node"))
        }
        _ => Ok(()),
    }
}

fn either(left: Nodes, right: Nodes) -> Nodes {
    Some(left?.into_iter().chain(right?).collect())
}

fn each<'a>(parts: impl IntoIterator<Item = &'a Expr>, focus: &Nodes) -> Result<Nodes, String> {
    for part in parts {
        walk(part, focus)?;
    }
    Ok(None)
}

fn walk(expr: &Expr, focus: &Nodes) -> Result<Nodes, String> {
    match expr {
        Expr::Context => Ok(focus.clone()),
        Expr::Step(Axis::Attribute, test, predicates) => {
            if let Test::Named(name) = test {
                known(name, focus)?;
            }
            each(predicates.iter(), &None)
        }
        Expr::Step(axis, test, predicates) => {
            let reached = match test {
                Test::Named(name) => Some(BTreeSet::from([name.to_string()])),
                _ if *axis == Axis::Own => focus.clone(),
                _ => None,
            };
            each(predicates.iter(), &reached)?;
            Ok(reached)
        }
        Expr::Path(base, step) | Expr::Each(base, step) => walk(step, &walk(base, focus)?),
        Expr::Filter(base, predicate) => {
            let reached = walk(base, focus)?;
            walk(predicate, &reached)?;
            Ok(reached)
        }
        Expr::Sets(kind, left, right) => {
            let (left, right) = (walk(left, focus)?, walk(right, focus)?);
            Ok(if *kind == Sets::Union { either(left, right) } else { left })
        }
        Expr::If(condition, then, otherwise) => {
            walk(condition, focus)?;
            Ok(either(walk(then, focus)?, walk(otherwise, focus)?))
        }
        Expr::Inline(lambda) => walk(&lambda.body, &None).map(|_| None),
        Expr::Sequence(parts) | Expr::Array(parts) | Expr::Call(_, parts) => each(parts, focus),
        Expr::Dynamic(function, arguments) => each(std::iter::once(&**function).chain(arguments), focus),
        Expr::Map(entries) => each(entries.iter().flat_map(|(key, value)| [key, value]), focus),
        Expr::Lookup(base, Key::Computed(key)) => each([&**base, &**key], focus),
        Expr::Lookup(base, _) => each([&**base], focus),
        Expr::OwnLookup(Key::Computed(key)) => each([&**key], focus),
        Expr::For(_, first, second) | Expr::Quantified(_, _, first, second) => each([&**first, &**second], focus),
        Expr::Let(_, value, body, _) => {
            walk(value, focus)?;
            walk(body, focus)
        }
        Expr::Or(left, right)
        | Expr::And(left, right)
        | Expr::General(_, left, right)
        | Expr::Single(_, left, right)
        | Expr::Nodes(_, left, right)
        | Expr::Concat(left, right)
        | Expr::Range(left, right)
        | Expr::Math(_, left, right) => each([&**left, &**right], focus),
        Expr::Negate(inner) => each([&**inner], focus),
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
