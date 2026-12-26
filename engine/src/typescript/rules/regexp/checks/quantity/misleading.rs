//! no-misleading-capturing-group: a capturing group whose first quantifiers can be simplified away, or whose last
//! quantifier gives characters up to a quantifier after the group.
use super::simplify::{can_simplify, replacement};
use super::{cause, quoted, single_repeated};
use crate::typescript::rules::regexp::analysis::cache::Analysis;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::analysis::chars::print::source;
use crate::typescript::rules::regexp::analysis::first::follow::{Ops, follow_after};
use crate::typescript::rules::regexp::analysis::{is_empty, is_potentially_zero_length, matches_backward};
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::automata::parser::Parser;
use crate::typescript::rules::regexp::run::Run;
use std::cell::RefCell;

const RULE: &str = "regexp/no-misleading-capturing-group";
const MISLEADING: &str = "This makes the capturing group misleading, because";

/// `getStartQuantifiers`: the quantifiers always at the start of the element in the direction.
fn start_quantifiers(analysis: &Analysis, id: Id, backward: bool, found: &mut Vec<Id>) {
    let pattern = analysis.pattern;
    let node = pattern.node(id);
    match node.kind {
        Kind::Alternative => {
            let mut elements = node.children.clone();
            if backward {
                elements.reverse();
            }
            if let Some(first) = elements
                .into_iter()
                .find(|element| !is_empty(pattern, *element, analysis.flags))
            {
                start_quantifiers(analysis, first, backward, found);
            }
        }
        Kind::Group => node
            .children
            .iter()
            .for_each(|alternative| start_quantifiers(analysis, *alternative, backward, found)),
        Kind::Quantifier => {
            found.push(id);
            if node.max == 1.0 {
                start_quantifiers(analysis, node.children[0], backward, found);
            }
        }
        _ => {}
    }
}

fn starts_of(analysis: &Analysis, group: Id, backward: bool) -> Vec<Id> {
    let mut found = Vec::new();
    for alternative in analysis.pattern.children(group) {
        start_quantifiers(analysis, *alternative, backward, &mut found);
    }
    found
}

struct Trader {
    quantifier: Id,
    intersection: CharSet,
}

struct Trading<'a, 'p> {
    analysis: &'a Analysis<'p>,
    found: Vec<Trader>,
}

impl Ops<CharSet> for Trading<'_, '_> {
    fn join(&mut self, states: Vec<CharSet>) -> CharSet {
        states
            .iter()
            .fold(self.analysis.empty(), |union, state| union.union(state))
    }

    fn enter(&mut self, id: Id, state: CharSet, _backward: bool) -> CharSet {
        let node = self.analysis.pattern.node(id);
        if node.kind == Kind::Quantifier && node.min != node.max {
            let intersection = single_repeated(self.analysis, id).intersect(&state);
            if !intersection.is_empty() {
                self.found.push(Trader {
                    quantifier: id,
                    intersection,
                });
            }
        }
        state
    }

    fn leave(&mut self, id: Id, state: CharSet) -> CharSet {
        match self.analysis.pattern.node(id).kind {
            Kind::CapturingGroup | Kind::Group | Kind::Quantifier => state,
            _ => state.intersect(&single_repeated(self.analysis, id)),
        }
    }

    fn continue_into(&mut self, id: Id, state: &CharSet) -> bool {
        !matches!(self.analysis.pattern.node(id).kind, Kind::Assertion(_)) && !state.is_empty()
    }

    fn continue_after(&mut self, _id: Id, state: &CharSet) -> bool {
        !state.is_empty()
    }
}

pub fn check(run: &mut Run) {
    if !run.wants(RULE) {
        return;
    }
    let parser = RefCell::new(Parser::new(run.pattern, run.flags));
    for group in 0..run.pattern.nodes.len() {
        if run.pattern.node(group).kind == Kind::CapturingGroup {
            starts(run, &parser, group);
            ends(run, group);
        }
    }
}

fn starts(run: &mut Run, parser: &RefCell<Parser>, group: Id) {
    let backward = matches_backward(run.pattern, group);
    for quantifier in starts_of(&run.analysis, group, backward) {
        let Some(dependencies) = can_simplify(&run.analysis, parser, quantifier) else {
            return;
        };
        let cause = cause(run, &dependencies);
        let fix = replacement(&run.analysis, quantifier).unwrap_or_else(|| {
            run.refused = true;
            String::new()
        });
        let quant = run.mention(quantifier);
        let message = if run.pattern.node(quantifier).min == 0.0 {
            format!(
                "{quant} can be removed because it is already included by {cause}. {MISLEADING} it actually \
                captures less text than its pattern suggests."
            )
        } else {
            let fix = quoted(&fix);
            format!(
                "{quant} can be replaced with {fix} because of {cause}. {MISLEADING} it actually captures less \
                text than its pattern suggests."
            )
        };
        run.report_node(RULE, quantifier, message);
    }
}

fn ends(run: &mut Run, group: Id) {
    let backward = matches_backward(run.pattern, group);
    for quantifier in starts_of(&run.analysis, group, !backward) {
        let node = run.pattern.node(quantifier).clone();
        if !node.greedy || node.min == node.max {
            continue;
        }
        let repeated = single_repeated(&run.analysis, quantifier);
        if repeated.is_empty() {
            continue;
        }
        let mut trading = Trading {
            analysis: &run.analysis,
            found: Vec::new(),
        };
        follow_after(run.pattern, quantifier, repeated, &mut trading, backward);
        let traders = trading.found;
        for trader in traders {
            let other = run.pattern.node(trader.quantifier);
            if run.pattern.descendants(group).contains(&trader.quantifier) {
                continue;
            }
            if other.min >= 1.0 && !is_potentially_zero_length(run.pattern, other.children[0], run.flags) {
                let chars = source(&trader.intersection, run.flags);
                let (quant, other) = (run.mention(quantifier), run.mention(trader.quantifier));
                let message = format!(
                    "The quantifier {quant} can exchange characters ({chars}) with {other}. {MISLEADING} the \
                    quantifier will capture fewer characters than its pattern suggests."
                );
                run.report_node(RULE, quantifier, message);
            }
        }
    }
}
