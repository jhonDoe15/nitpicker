//! Ported from `keyed/entries/function-reads.mts`: the entries one function asks for, in one walk of its body.
mod retried_names;
use super::makers::{own_nodes, returned_from, static_method};
use crate::typescript::rules::runtime::lifecycles::scopes::source_of;
use crate::typescript::rules::support::nodes::{name_of, unwrap_expression};
use crate::typescript::rules::support::view::Node;
use retried_names::retried_name;
use std::collections::{HashMap, HashSet};

/// The text of a map and of a key.
pub type Entry = (String, String);

#[derive(Default)]
pub struct FunctionReads {
    pub asked: HashSet<Entry>,
    pub names: HashMap<Entry, HashSet<String>>,
    pub served_names: HashSet<String>,
    pub served_entries: HashSet<Entry>,
    pub handled_apart: HashSet<String>,
    /// Where a name is first cleared because its promise failed.
    pub retried_from: HashMap<String, u32>,
}

pub fn value_of(node: Node) -> Node {
    let inner = unwrap_expression(node);
    let awaited = if inner.is("AwaitExpression") {
        inner.node("argument")
    } else {
        None
    };
    awaited.map_or(inner, unwrap_expression)
}

pub fn entry_of(source: &str, map: Node, key: Node) -> Entry {
    let written = |node: Node| source_of(source, unwrap_expression(node)).to_string();
    (written(map), written(key))
}

pub fn entry_asked(source: &str, node: Node, method: &str) -> Option<Entry> {
    let (_, receiver) = static_method(node).filter(|(name, _)| name == method)?;
    Some(entry_of(source, receiver, *node.nodes("arguments").first()?))
}

fn assigned_in(node: Node) -> Option<(Node, Node)> {
    match node.kind() {
        "VariableDeclarator" => node.node("id").zip(node.node("init")),
        "AssignmentExpression" => node.node("left").zip(node.node("right")),
        _ => None,
    }
}

fn served_parts<'v>(written: Node<'v>, found: &mut Vec<Node<'v>>) {
    let value = value_of(written);
    found.push(value);
    let parts: Vec<Node> = match value.kind() {
        "LogicalExpression" => ["left", "right"]
            .into_iter()
            .filter_map(|key| value.node(key))
            .collect(),
        "ConditionalExpression" => ["consequent", "alternate"]
            .into_iter()
            .filter_map(|key| value.node(key))
            .collect(),
        _ => static_method(value)
            .filter(|(name, _)| name == "then")
            .map(|(_, receiver)| receiver)
            .into_iter()
            .collect(),
    };
    for part in parts {
        served_parts(part, found);
    }
}

fn handled_apart(node: Node) -> Option<String> {
    let (_, receiver) = static_method(node).filter(|(name, _)| name == "catch" || name == "then")?;
    let dropped = node
        .parent()
        .is_some_and(|parent| matches!(parent.kind(), "ExpressionStatement" | "UnaryExpression"));
    name_of(Some(receiver)).filter(|_| dropped)
}

pub fn is_nothing(node: Node) -> bool {
    (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
        || node.is_null_value()
        || (node.is("UnaryExpression") && node.text("operator").as_deref() == Some("void"))
}

impl FunctionReads {
    pub fn of(source: &str, function: Node) -> Self {
        let mut reads = FunctionReads::default();
        let nodes = function.node("body").map_or_default(own_nodes);
        let mut served = Vec::new();
        for value in returned_from(function) {
            served_parts(value, &mut served);
        }
        for node in nodes {
            reads
                .asked
                .extend(entry_asked(source, node, "get").or_else(|| entry_asked(source, node, "has")));
            reads.handled_apart.extend(handled_apart(node));
            if let Some(name) = retried_name(node, function) {
                let first = reads.retried_from.entry(name).or_insert(node.start());
                *first = node.start().min(*first);
            }
            if let Some(argument) = node.node("argument").filter(|_| node.is("AwaitExpression")) {
                served_parts(argument, &mut served);
            }
            let assigned = assigned_in(node)
                .and_then(|(target, value)| name_of(Some(target)).zip(entry_asked(source, value_of(value), "get")));
            if let Some((name, entry)) = assigned {
                reads.names.entry(entry).or_default().insert(name);
            }
        }
        for value in served {
            reads
                .served_names
                .extend(name_of(Some(value)).filter(|_| value.is("Identifier")));
            reads.served_entries.extend(entry_asked(source, value, "get"));
        }
        reads
    }
}
