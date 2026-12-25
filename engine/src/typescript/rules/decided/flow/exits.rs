//! `flow/exits.mts` and `flow/closures.mts`: how a branch leaves, and the facts a function captures where it is
//! created.
use crate::typescript::rules::decided::facts::Fact;
use crate::typescript::rules::decided::scan::{Scan, inside, outside_functions, pattern_names};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

fn jump(node: Node) -> Option<&'static str> {
    match node.kind() {
        "ReturnStatement" => Some("returns"),
        "ThrowStatement" => Some("throws"),
        "BreakStatement" => Some("breaks"),
        "ContinueStatement" => Some("continues"),
        _ => None,
    }
}

/// `statementsOf`: a block's statements, or the statement alone.
pub fn statements_of(node: Option<Node>) -> Vec<Node> {
    match node {
        None => Vec::new(),
        Some(block) if block.is("BlockStatement") => block.nodes("body"),
        Some(statement) => vec![statement],
    }
}

/// `exitOf`: how a branch always leaves, when it does.
pub fn exit_of(node: Option<Node>) -> Option<&'static str> {
    let last = statements_of(node).last().copied();
    if let Some(found) = last.and_then(jump) {
        return Some(found);
    }
    let mut pending = vec![node];
    let mut at = 0;
    while let Some(current) = pending.get(at).copied() {
        at += 1;
        let last = statements_of(current).last().copied();
        match last {
            Some(statement) if statement.is("IfStatement") && statement.node("alternate").is_some() => {
                pending.push(statement.node("consequent"));
                pending.push(statement.node("alternate"));
            }
            Some(statement) if jump(statement).is_some() => {}
            _ => return None,
        }
    }
    Some("leaves")
}

fn declared_names(node: Node) -> Vec<String> {
    match node.kind() {
        "VariableDeclarator" => node.node("id").map(pattern_names).unwrap_or_default(),
        "FunctionDeclaration" | "ClassDeclaration" => node
            .node("id")
            .and_then(|id| id.name())
            .map(|name| vec![name.into_owned()])
            .unwrap_or_default(),
        "CatchClause" => node.node("param").map(pattern_names).unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn declared_in(function: Node) -> HashSet<String> {
    let mut names: HashSet<String> = function.nodes("params").into_iter().flat_map(pattern_names).collect();
    if let Some(body) = function.node("body") {
        names.extend(inside(body).into_iter().flat_map(declared_names));
    }
    names
}

impl<'s> Scan<'s, '_> {
    fn carried(&self, facts: &[Fact], function: Node) -> Vec<Fact> {
        let own = declared_in(function);
        facts
            .iter()
            .filter(|known| {
                !known.reads_members
                    && known
                        .names
                        .iter()
                        .all(|name| !(self.is_mutable(name) || own.contains(name)))
            })
            .cloned()
            .collect()
    }

    /// `recordCaptures`: for each function in the expressions, the facts about names that cannot change.
    pub fn record_captures(&self, expressions: &[Node<'s>], facts: &[Fact]) {
        for expression in expressions {
            for function in outside_functions(*expression)
                .into_iter()
                .filter(|node| is_function(*node))
            {
                let carried = self.carried(facts, function);
                self.captured.borrow_mut().insert(function.index, carried);
            }
        }
    }
}
