//! optimal-lookaround-quantifier: a lookaround alternative that ends, in its direction, with a quantifier of no
//! fixed count.
use crate::typescript::rules::regexp::ast::{Id, Kind, Look};
use crate::typescript::rules::regexp::checks::quantifiers::{Quant, quant_text};
use crate::typescript::rules::regexp::run::Run;

const RULE: &str = "regexp/optimal-lookaround-quantifier";

/// `extractInvalidQuantifiers`.
fn invalid(run: &Run, alternatives: &[Id], ahead: bool, found: &mut Vec<Id>) {
    for alternative in alternatives {
        let elements = run.pattern.children(*alternative);
        let Some(&last) = (if ahead { elements.last() } else { elements.first() }) else {
            continue;
        };
        let node = run.pattern.node(last);
        match node.kind {
            Kind::Quantifier
                if node.min != node.max && !run.pattern.has_descendant(node.children[0], Kind::CapturingGroup) =>
            {
                found.push(last);
            }
            Kind::Group => invalid(run, &node.children, ahead, found),
            _ => {}
        }
    }
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) {
        return;
    }
    for id in 0..run.pattern.nodes.len() {
        let Kind::Assertion(look @ (Look::Lookahead | Look::Lookbehind)) = run.pattern.node(id).kind else {
            continue;
        };
        let ahead = look == Look::Lookahead;
        let mut found = Vec::new();
        invalid(run, run.pattern.children(id), ahead, &mut found);
        let side = if ahead { "end" } else { "start" };
        for quantifier in found {
            let node = run.pattern.node(quantifier).clone();
            let expression = run.mention(quantifier);
            let element = run.raw(node.children[0]);
            let start = format!(
                "The quantified expression {expression} at the {side} of the expression tree should only be \
                matched a constant number of times."
            );
            let message = match node.min {
                0.0 => format!("{start} The expression can be removed without affecting the lookaround."),
                1.0 => format!(
                    "{start} The expression can be replaced with '{element}' (no quantifier) without affecting \
                    the lookaround."
                ),
                min => {
                    let count = quant_text(Quant {
                        min,
                        max: min,
                        greedy: None,
                    });
                    format!(
                        "{start} The expression can be replaced with '{element}{count}' without affecting the \
                        lookaround."
                    )
                }
            };
            run.report_node(RULE, quantifier, message);
        }
    }
}
