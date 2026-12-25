//! What evaluating an expression does to the answer of a run: it may answer, or hand the response to a function that
//! may answer.
use super::super::File;
use super::super::answers::{continuation, hands_on, is_any_answer, response};
use super::state::Stage;
use crate::typescript::rules::handlers::walk::{is_function, named_member};
use crate::typescript::rules::support::view::Node;

const STAGES: [Stage; 3] = [Stage::Open, Stage::Handed, Stage::Answered];

/// The stages of the ways through an expression that started at `stage`.
pub fn after<'s>(file: &File<'_, '_, 's>, expression: Node<'s>, stage: Stage) -> Vec<Stage> {
    if stage == Stage::Answered {
        return vec![stage];
    }
    if let Some(known) = file.memory.stages.borrow().get(&(expression.index, stage)) {
        return known.clone();
    }
    let reached = unique(through(file, expression, &[stage]));
    file.memory
        .stages
        .borrow_mut()
        .insert((expression.index, stage), reached.clone());
    reached
}

fn unique(reached: Vec<Stage>) -> Vec<Stage> {
    STAGES.into_iter().filter(|stage| reached.contains(stage)).collect()
}

/// The arguments of a call that run when nothing failed: not the callback of a `.catch(..)`.
fn arguments_without_failure(call: Node) -> Vec<Node> {
    let mut given = call.nodes("arguments");
    match call.node("callee").and_then(named_member).as_deref() {
        Some("catch") => given.clear(),
        Some("then") => given.truncate(1),
        _ => {}
    }
    given
}

fn through<'s>(file: &File<'_, '_, 's>, node: Node<'s>, stages: &[Stage]) -> Vec<Stage> {
    if is_function(node) {
        return stages.to_vec();
    }
    let first = |field: &str| {
        node.node(field)
            .map_or_else(|| stages.to_vec(), |child| through(file, child, stages))
    };
    if continuation::guarded_call(node).is_some_and(|call| is_any_answer(file, call)) {
        return vec![Stage::Answered];
    }
    if node.is("LogicalExpression") {
        let left = first("left");
        let right = node
            .node("right")
            .map(|right| through(file, right, &left))
            .unwrap_or_default();
        return unique([left, right].concat());
    }
    if node.is("ConditionalExpression") {
        let tested = first("test");
        let arms = [node.node("consequent"), node.node("alternate")];
        return unique(
            arms.into_iter()
                .flatten()
                .flat_map(|arm| through(file, arm, &tested))
                .collect(),
        );
    }
    let below = node
        .children()
        .into_iter()
        .fold(stages.to_vec(), |reached, child| through(file, child, &reached));
    if !node.is("CallExpression") && !node.is("NewExpression") {
        return below;
    }
    if is_any_answer(file, node) || response::breaks_off(file, node) || response::settles_deferred(node) {
        return vec![Stage::Answered];
    }
    let hands = arguments_without_failure(node)
        .into_iter()
        .any(|argument| hands_on(file, argument));
    let handed = |stage: Stage| {
        if hands && stage == Stage::Open {
            Stage::Handed
        } else {
            stage
        }
    };
    unique(below.into_iter().map(handed).collect())
}
