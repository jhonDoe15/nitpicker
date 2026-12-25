//! Rules on alternatives, groups and backreferences: no-empty-alternative, no-empty-group,
//! no-empty-capturing-group, no-useless-backreference, no-potentially-useless-backreference.
use crate::typescript::rules::regexp::analysis::{
    closest_ancestor, is_empty_backreference, is_strict_backreference, is_zero_length, matches_backward,
};
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::run::{Run, mention};

const EMPTY_ALTERNATIVE: &str = "regexp/no-empty-alternative";
const EMPTY_GROUP: &str = "regexp/no-empty-group";
const EMPTY_CAPTURE: &str = "regexp/no-empty-capturing-group";
const USELESS_REFERENCE: &str = "regexp/no-useless-backreference";
const POTENTIALLY_USELESS: &str = "regexp/no-potentially-useless-backreference";

pub fn check(run: &mut Run) {
    for id in 0..run.pattern.nodes.len() {
        let kind = run.pattern.node(id).kind;
        match kind {
            Kind::Pattern | Kind::Group | Kind::CapturingGroup | Kind::ClassStringDisjunction => {
                empty_alternative(run, id);
                if kind != Kind::Pattern
                    && kind != Kind::ClassStringDisjunction
                    && run
                        .pattern
                        .children(id)
                        .iter()
                        .all(|alternative| run.pattern.children(*alternative).is_empty())
                {
                    run.report_node(EMPTY_GROUP, id, "Unexpected empty group.".to_string());
                }
                if kind == Kind::CapturingGroup && is_zero_length(run.pattern, id, run.flags) {
                    run.report_node(EMPTY_CAPTURE, id, "Unexpected capture empty.".to_string());
                }
            }
            Kind::Backreference => {
                useless_backreference(run, id);
                if run.wants(POTENTIALLY_USELESS)
                    && !is_empty_backreference(run.pattern, id, run.flags)
                    && !is_strict_backreference(run.pattern, id)
                {
                    let message = "Some paths leading to the backreference do not go through the referenced capturing group or the captured text might be reset before reaching the backreference.";
                    run.report_node(POTENTIALLY_USELESS, id, message.to_string());
                }
            }
            _ => {}
        }
    }
}

/// The first empty alternative of two or more, at the `|` before it when it is the last, else at the one after it.
fn empty_alternative(run: &mut Run, id: Id) {
    let alternatives = run.pattern.children(id).to_vec();
    if alternatives.len() < 2 {
        return;
    }
    let Some((index, alternative)) = alternatives
        .iter()
        .enumerate()
        .find(|(_, alternative)| run.pattern.children(**alternative).is_empty())
    else {
        return;
    };
    let at = run.pattern.node(*alternative).start;
    let range = if index == alternatives.len() - 1 {
        (at - 1, at)
    } else {
        (at, at + 1)
    };
    run.report(
        EMPTY_ALTERNATIVE,
        range,
        "This empty alternative might be a mistake. If not, use a quantifier instead.".to_string(),
    );
}

/// `getUselessMessageId`: why a backreference to `group` can never see its capture.
fn useless_reason(run: &Run, reference: Id, group: Id) -> Option<&'static str> {
    let pattern = run.pattern;
    let closest = closest_ancestor(pattern, reference, group);
    if closest == group {
        return Some("nested");
    }
    if pattern.node(closest).kind != Kind::Alternative {
        return Some("disjunctive");
    }
    let negated_between = pattern
        .ancestors(group)
        .take_while(|ancestor| *ancestor != closest)
        .any(|ancestor| pattern.node(ancestor).is_lookaround() && pattern.node(ancestor).negate);
    if negated_between {
        return Some("intoNegativeLookaround");
    }
    let (reference_node, group_node) = (pattern.node(reference), pattern.node(group));
    let backward = matches_backward(pattern, closest);
    if !backward && reference_node.end <= group_node.start {
        return Some("forward");
    }
    if backward && group_node.end <= reference_node.start {
        return Some("backward");
    }
    is_zero_length(pattern, group, run.flags).then_some("empty")
}

fn useless_backreference(run: &mut Run, id: Id) {
    if !run.wants(USELESS_REFERENCE) {
        return;
    }
    let mut problems = Vec::new();
    for group in run.pattern.node(id).resolved.clone() {
        let Some(reason) = useless_reason(run, id, group) else {
            return;
        };
        problems.push((reason, group));
    }
    let same: Vec<(&str, Id)> = problems
        .iter()
        .copied()
        .filter(|(reason, _)| *reason != "disjunctive")
        .collect();
    let chosen = if same.is_empty() { problems } else { same };
    let Some(&(reason, group)) = chosen.first() else { return };
    let others = match chosen.len() - 1 {
        0 => String::new(),
        1 => " and another group".to_string(),
        count => format!(" and other {count} groups"),
    };
    let (reference_raw, group_raw) = (run.raw(id), run.raw(group));
    let (reference, group) = (mention(&reference_raw), mention(&group_raw));
    let tail = match reason {
        "nested" => "from within that group.",
        "forward" => "which appears later in the pattern.",
        "backward" => "which appears before in the same lookbehind.",
        "disjunctive" => "which is in another alternative.",
        "intoNegativeLookaround" => "which is in a negative lookaround.",
        _ => "which always captures zero characters.",
    };
    let message = format!("Backreference {reference} will be ignored. It references group {group}{others} {tail}");
    run.report_node(USELESS_REFERENCE, id, message);
}
