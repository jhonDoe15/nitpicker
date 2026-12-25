//! FindUnsatisfiedObligation: a stream, `Statement` or `ResultSet` that some way out of a method leaves open, counted
//! per type as SpotBugs counts them (see `policy`). OBL_UNSATISFIED_OBLIGATION when a path without a checked
//! exception edge leaves one open, else OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE when a path through such an edge
//! does; once per method and type, priority 2, on the line of the step that opened the first obligation still open.
//! Of the ways out that leave one open, the one whose step comes first in the order SpotBugs builds its blocks counts;
//! where paths join with the same counts, the path with the fewest calls since that step, then before it, is kept
//! (see `flow`). Methods, constructors, lambdas and static initializers each count as a method.
mod closing;
mod flow;
mod helpers;
mod policy;

use super::super::{Context, names, place};
use super::streams::{line_of, ranks};
use crate::engine::source::{named_children, walk};
use crate::java::flow::cfg;
use crate::java::types::scope::enclosing_types;
use std::collections::BTreeMap;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    "OBL_UNSATISFIED_OBLIGATION",
    "OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE",
];
const WORDS: &[&str] = &["new ", "Statement", "prepare", "executeQuery", "getResourceAsStream"];

/// The bodies to follow, each with the name SpotBugs gives its method.
fn units<'a>(context: &Context<'a>) -> Vec<(Node<'a>, String)> {
    let mut found: Vec<(Node, String)> = super::bodies(context)
        .into_iter()
        .filter_map(|body| Some((body, names::around(context, body)?)))
        .collect();
    walk(context.file.tree.root_node(), |node| {
        if node.kind() != "static_initializer" {
            return;
        }
        let body = named_children(node).into_iter().find(|part| part.kind() == "block");
        let Some(own) = enclosing_types(context.resolver.scope, node).into_iter().next() else {
            return;
        };
        let binary = names::binary(context, &own);
        let simple = binary.rsplit(['.', '$']).next().unwrap_or(&binary).to_string();
        found.extend(body.map(|body| (body, format!("{binary}.<static initializer for {simple}>()"))));
    });
    found
}

/// The line javac gives a step that may open an obligation.
fn line(context: &Context, step: Node) -> usize {
    match step.kind() {
        "object_creation_expression" | "method_invocation" => line_of(context, step),
        _ => 0,
    }
}

pub fn unsatisfied(context: &Context) {
    for (body, label) in units(context) {
        let text = context.text(body);
        if !WORDS.iter().any(|word| text.contains(word)) {
            continue;
        }
        let graph = cfg::build_with(context.file, body, &|_| Vec::new(), true);
        let steps: Vec<Node> = graph
            .blocks
            .iter()
            .flat_map(|block| block.steps.iter().copied())
            .collect();
        let rank: BTreeMap<usize, (usize, usize)> = steps
            .iter()
            .zip(ranks(&graph, &steps))
            .map(|(step, rank)| (step.id(), (line(context, *step), rank)))
            .collect();
        let outcome = flow::run(context, &graph, &rank, closing::Closing::of(context, body, &graph));
        if outcome.given_up {
            continue;
        }
        let at: BTreeMap<usize, Node> = steps.iter().map(|step| (rank[&step.id()].1, *step)).collect();
        let first = |kind: usize, exceptional: bool| {
            let leaking = outcome
                .exits
                .iter()
                .filter(|(state, _)| state.exceptional == exceptional && state.open[kind] > 0);
            leaking
                .map(|(_, starts)| (starts[kind].2, starts[kind]))
                .min()
                .map(|(_, start)| start)
        };
        let normal = (0..policy::TYPES.len()).any(|kind| first(kind, false).is_some());
        for (kind, name) in policy::TYPES.iter().enumerate() {
            let (pattern, (_, _, start, line), suffix) = match (first(kind, false), first(kind, true)) {
                (Some(start), _) => (PATTERNS[0], start, ""),
                (None, Some(start)) if !normal => (PATTERNS[1], start, " on checked exception"),
                _ => continue,
            };
            let Some(site) = at.get(&start).copied().filter(|_| context.wants(&[pattern])) else {
                continue;
            };
            let message = format!("{label} may fail to clean up {name}{suffix}");
            context.report_placed(pattern, site, line, message, place::function(&label), 2);
        }
    }
}
