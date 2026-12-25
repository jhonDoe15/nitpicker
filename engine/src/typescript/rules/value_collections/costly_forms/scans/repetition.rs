//! `repetition.mts`: whether a search runs more than once.
use super::super::runs::{Role, repeated_role};
use super::fixed::{LOOPS, only_fixed_repeats, repeats};
use crate::typescript::rules::repeated_runs::{is_function, some_node};
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::view::Node;

const LEAVING: &[&str] = &["BreakStatement", "ReturnStatement", "ThrowStatement"];

fn exit_of(node: Node) -> Option<Node> {
    if LEAVING.contains(&node.kind()) {
        return Some(node);
    }
    let statements = match node.kind() {
        "BlockStatement" => node.nodes("body"),
        "SwitchCase" => node.nodes("consequent"),
        _ => return None,
    };
    let last = *statements.last().filter(|last| LEAVING.contains(&last.kind()))?;
    (!some_node(node, &mut |child| child.is("ContinueStatement"))).then_some(last)
}

fn leaves_every_repeat(exit: Node, repeating: &[Node], between: &[Node]) -> bool {
    match exit.kind() {
        "ThrowStatement" => !between.iter().any(|node| node.is("TryStatement")),
        "ReturnStatement" => repeating.iter().all(|node| LOOPS.contains(&node.kind())),
        _ => {
            matches!(repeating, [only] if LOOPS.contains(&only.kind()))
                && !between.iter().any(|node| node.is("SwitchStatement"))
        }
    }
}

pub fn runs_once(node: Node, boundary: Node) -> bool {
    let ancestors: Vec<Node> = node.ancestors().collect();
    let repeating: Vec<Node> = ancestors
        .iter()
        .copied()
        .filter(|ancestor| !ancestor.contains(boundary) && repeats(*ancestor))
        .collect();
    let Some(nearest) = repeating.first() else { return false };
    let end = ancestors
        .iter()
        .position(|ancestor| ancestor == nearest)
        .unwrap_or(ancestors.len());
    let between = &ancestors[..end];
    if between.iter().any(|ancestor| is_function(*ancestor)) {
        return false;
    }
    between
        .iter()
        .any(|ancestor| exit_of(*ancestor).is_some_and(|exit| leaves_every_repeat(exit, &repeating, between)))
}

/// `isRepeated`.
pub fn is_repeated<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>, boundary: Node<'v>) -> bool {
    repeated_role(node, boundary, false).is_some_and(|role| role != Role::Handler)
        && !only_fixed_repeats(module, node, boundary)
        && !runs_once(node, boundary)
}

/// `repeatsAround`.
pub fn repeats_around(node: Node) -> Vec<Node> {
    node.ancestors()
        .filter(|ancestor| !is_function(*ancestor) && repeats(*ancestor))
        .collect()
}
