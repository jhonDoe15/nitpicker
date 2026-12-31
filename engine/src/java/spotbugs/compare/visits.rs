//! The order SpotBugs meets the findings of one method in: of those it folds into one, the first met gives the line.
//! It takes the blocks breadth first, the way where a test fails before the one where it holds, so what follows a
//! loop comes before the loop's body and an `else` before its `if`. An instruction that may throw starts a block of
//! its own behind an empty one, so a way with many calls on it falls behind.
use super::super::Context;
use super::super::resources::streams::{next_blocks, through};
use super::order;
use crate::engine::source::parent;
use crate::java::flow::cfg::{self, Cfg};
use crate::java::types::model::Type;
use std::collections::{HashMap, VecDeque};
use tree_sitter::Node;

const HOLDERS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "lambda_expression",
];

fn body(node: Node) -> Option<Node> {
    let holder = crate::engine::source::ancestor(node, &[HOLDERS, &["class_body"]].concat())?;
    (HOLDERS.contains(&holder.kind()))
        .then(|| holder.child_by_field_name("body"))
        .flatten()
}

/// Whether the compiled code of a step may throw.
fn throws(context: &Context, step: Node) -> bool {
    let divides = || {
        let operator = step.child_by_field_name("operator");
        let whole = |kind: Type| matches!(kind, Type::Primitive(name) if !matches!(name, "float" | "double"));
        operator.is_some_and(|operator| matches!(operator.kind(), "/" | "%"))
            && context.resolver.type_of(step).is_some_and(whole)
    };
    matches!(
        step.kind(),
        "method_invocation"
            | "object_creation_expression"
            | "explicit_constructor_invocation"
            | "array_access"
            | "field_access"
            | "cast_expression"
            | "array_creation_expression"
            | "synchronized_statement"
    ) || step.kind() == "binary_expression" && divides()
}

/// Where each step is met first.
fn met(context: &Context, graph: &Cfg, positions: &mut HashMap<usize, usize>) {
    let mut seen = vec![false; graph.blocks.len()];
    let mut queue = VecDeque::from([(0usize, 0usize, false)]);
    let mut handlers: VecDeque<usize> = VecDeque::new();
    seen[0] = true;
    while let Some((block, from, waits)) = queue.pop_front().or_else(|| {
        let next = handlers.iter().position(|next| !seen[*next])?;
        let next = handlers.drain(..=next).next_back()?;
        seen[next] = true;
        Some((next, 0, false))
    }) {
        if waits {
            queue.push_back((block, from, false));
            continue;
        }
        let here = &graph.blocks[block];
        let steps = &here.steps[from..];
        let count = steps
            .iter()
            .skip(1)
            .position(|step| throws(context, *step))
            .map(|at| at + 1);
        for step in &steps[..count.unwrap_or(steps.len())] {
            let position = positions.len();
            positions.entry(step.id()).or_insert(position);
        }
        if let Some(count) = count {
            queue.push_back((block, from + count, true));
            continue;
        }
        for to in next_blocks(graph, block).into_iter().map(|to| through(graph, to)) {
            if !seen[to] {
                seen[to] = true;
                queue.push_back((to, 0, false));
            }
        }
        handlers.extend(here.catches.iter().flatten().map(|catch| catch.block));
    }
}

/// Sorts findings as SpotBugs meets them.
pub fn sort<'a, T>(context: &Context, found: &mut [T], node: impl Fn(&T) -> Node<'a>) {
    let mut bodies: HashMap<usize, (Node, usize)> = HashMap::new();
    for body in found.iter().filter_map(|found| body(node(found))) {
        bodies.entry(body.id()).or_insert((body, 0)).1 += 1;
    }
    let mut positions: HashMap<usize, usize> = HashMap::new();
    for (body, _) in bodies.into_values().filter(|(_, count)| *count > 1) {
        let graph = cfg::build_with(context.file, body, &|_| Vec::new(), true);
        met(context, &graph, &mut positions);
    }
    let position = |node: Node| {
        let mut at = Some(node);
        while let Some(current) = at {
            if let Some(position) = positions.get(&current.id()) {
                return *position;
            }
            at = parent(current);
        }
        0
    };
    found.sort_by_cached_key(|found| {
        let node = node(found);
        let (late, start) = order(node);
        (
            late,
            body(node).map_or(start, |body| body.start_byte()),
            position(node),
            start,
        )
    });
}
