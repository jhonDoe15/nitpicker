//! Rules on assertions: no-empty-lookarounds-assertion, no-optional-assertion, no-trivially-nested-assertion,
//! no-extra-lookaround-assertions.
use crate::typescript::rules::regexp::analysis::{are_potentially_empty, is_zero_length};
use crate::typescript::rules::regexp::ast::{Id, Kind, Look};
use crate::typescript::rules::regexp::run::Run;

const EMPTY_LOOKAROUND: &str = "regexp/no-empty-lookarounds-assertion";
const OPTIONAL: &str = "regexp/no-optional-assertion";
const NESTED: &str = "regexp/no-trivially-nested-assertion";
const EXTRA: &str = "regexp/no-extra-lookaround-assertions";

fn look_name(look: Look) -> &'static str {
    if look == Look::Lookahead {
        "lookahead"
    } else {
        "lookbehind"
    }
}

pub fn check(run: &mut Run) {
    for id in 0..run.pattern.nodes.len() {
        let node = run.pattern.node(id).clone();
        let Kind::Assertion(look) = node.kind else { continue };
        optional(run, id);
        if !node.is_lookaround() {
            continue;
        }
        if run.wants(EMPTY_LOOKAROUND) && are_potentially_empty(run.pattern, &node.children, run.flags) {
            let result = if node.negate { "reject" } else { "accept" };
            run.report_node(
                EMPTY_LOOKAROUND,
                id,
                format!(
                    "Unexpected empty {}. It will trivially {result} all inputs.",
                    look_name(look)
                ),
            );
        }
        nested(run, id);
        for alternative in &node.children {
            let elements = run.pattern.children(*alternative);
            let edge = if look == Look::Lookahead {
                elements.last()
            } else {
                elements.first()
            };
            let Some(&inner) = edge else { continue };
            let inner_node = run.pattern.node(inner);
            if inner_node.kind == node.kind && !inner_node.negate {
                let shape = if inner_node.children.len() == 1 {
                    "can be inlined"
                } else {
                    "can be converted into a group"
                };
                run.report_node(
                    EXTRA,
                    inner,
                    format!("This {} assertion is useless and {shape}.", look_name(look)),
                );
            }
        }
    }
}

/// no-optional-assertion: the nearest quantifier with a minimum of zero above the assertion makes it optional when
/// every path through the quantifier that holds the assertion consumes nothing.
fn optional(run: &mut Run, id: Id) {
    if !run.wants(OPTIONAL) {
        return;
    }
    let pattern = run.pattern;
    let Some(quantifier) = pattern
        .ancestors(id)
        .find(|at| pattern.node(*at).kind == Kind::Quantifier && pattern.node(*at).min == 0.0)
    else {
        return;
    };
    let mut element = id;
    while let Some(parent) = pattern.parent(element).filter(|parent| *parent != quantifier) {
        if pattern.node(parent).kind == Kind::Alternative {
            if pattern
                .children(parent)
                .iter()
                .any(|other| *other != element && !is_zero_length(pattern, *other, run.flags))
            {
                return;
            }
            let Some(holder) = pattern.parent(parent) else { return };
            element = holder;
        } else {
            let held = pattern.node(parent);
            if held.max > 1.0 && !is_zero_length(pattern, parent, run.flags) {
                return;
            }
            element = parent;
        }
    }
    let (quantifier_node, inner) = (pattern.node(quantifier), pattern.node(pattern.element(quantifier)));
    let text = run.text(inner.end, quantifier_node.end);
    let message = format!(
        "This assertion effectively optional and does not change the pattern. Either remove the assertion or change the parent quantifier '{text}'."
    );
    run.report_node(OPTIONAL, id, message);
}

/// no-trivially-nested-assertion: a lookaround that holds only another assertion.
fn nested(run: &mut Run, id: Id) {
    let pattern = run.pattern;
    let node = pattern.node(id);
    if !run.wants(NESTED)
        || pattern
            .parent(id)
            .is_some_and(|parent| pattern.node(parent).kind == Kind::Quantifier)
    {
        return;
    }
    let [alternative] = node.children.as_slice() else {
        return;
    };
    let [inner] = pattern.children(*alternative) else {
        return;
    };
    let inner_node = pattern.node(*inner);
    let Kind::Assertion(look) = inner_node.kind else { return };
    if node.negate
        && inner_node.is_lookaround()
        && inner_node.negate
        && pattern.has_descendant(*inner, Kind::CapturingGroup)
    {
        return;
    }
    if node.negate && matches!(look, Look::Start | Look::End) {
        return;
    }
    run.report_node(NESTED, id, "Unexpected trivially nested assertion.".to_string());
}
