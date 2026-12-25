//! `applySingleCharacterAssertion` (a one-character assertion before an optional loop splits it) and
//! `removeRejectedBranches` (the branches an assertion rejects go) of refa's `applyAssertions`.
use super::super::Ctx;
use super::super::analysis::{alternatives_always_consume, zero_length};
use super::super::first::{after, of_alternatives};
use super::super::util::{first_index, in_range, increment, position, single_character, try_remove_rejecting};
use super::apply::directed;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

pub fn is_kind(element: &Element, behind: bool) -> bool {
    matches!(element, Element::Assertion { behind: kind, .. } if *kind == behind)
}

/// `applySingleCharacterAssertion`.
pub fn single_character_assertion(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) {
    if elements.len() < 2 {
        return;
    }
    let step = increment(behind);
    let mut index = first_index(behind) + step;
    while in_range(elements.len(), index) {
        let assertion_at = position(elements.len(), index - step);
        let quantifier_at = position(elements.len(), index);
        let fits = match (&elements[assertion_at], &elements[quantifier_at]) {
            (
                assertion @ Element::Assertion { alternatives, .. },
                Element::Quantifier {
                    alternatives: inner,
                    min,
                    max,
                    ..
                },
            ) => {
                is_kind(assertion, behind)
                    && single_character(alternatives).is_some()
                    && *min == 0.0
                    && *max > 0.0
                    && alternatives_always_consume(inner)
            }
            _ => false,
        };
        if fits {
            ctx.signal();
            let lazy = match &mut elements[quantifier_at] {
                Element::Quantifier { min, lazy, .. } => {
                    *min += 1.0;
                    *lazy
                }
                _ => false,
            };
            let assertion = elements[assertion_at].clone();
            let quantifier = elements[quantifier_at].clone();
            let both = Concat {
                elements: directed(behind, vec![assertion.clone(), quantifier]),
                source: (0, 0),
            };
            let alone = Concat {
                elements: vec![assertion],
                source: (0, 0),
            };
            let mut alternatives = vec![both, alone];
            if lazy {
                alternatives.reverse();
            }
            elements[assertion_at] = Element::Alternation {
                alternatives,
                source: (0, 0),
            };
            elements.remove(quantifier_at);
        }
        index += step;
    }
}

/// `removeRejectedBranches`.
pub fn remove_rejected_branches(concat: &mut Concat, behind: bool, ctx: &mut Ctx) {
    if concat.elements.len() < 2 {
        return;
    }
    let step = increment(behind);
    let mut index = first_index(behind);
    while in_range(concat.elements.len(), index) {
        let elements = &concat.elements;
        let at = position(elements.len(), index);
        index += step;
        let Element::Assertion {
            alternatives,
            behind: kind,
            negate,
            ..
        } = &elements[at]
        else {
            continue;
        };
        if *kind != behind || (*negate && single_character(alternatives).is_none()) {
            continue;
        }
        let Some(parent) = next_parent(elements, index, step) else {
            continue;
        };
        let first = of_alternatives(alternatives, behind, ctx.max);
        if first.empty {
            continue;
        }
        let char = if *negate { first.char.negate() } else { first.char };
        let edge = *negate;
        if let Element::Quantifier {
            alternatives: inner,
            min,
            max,
            ..
        } = &elements[parent]
            && *min == 0.0
            && *max >= 1.0
        {
            let inner_first = of_alternatives(inner, behind, ctx.max);
            if !inner_first.empty {
                if inner_first.char.is_disjoint_with(&char) {
                    ctx.signal();
                    concat.elements.remove(parent);
                    continue;
                }
                let look = after(std::slice::from_ref(concat), &[(0, parent)], behind, ctx.max);
                if look.char.is_disjoint_with(&char) && !(look.edge && edge) {
                    ctx.signal();
                    if let Element::Quantifier { min, .. } = &mut concat.elements[parent] {
                        *min = 1.0;
                    }
                    continue;
                }
            }
        }
        match &mut concat.elements[parent] {
            Element::Alternation { alternatives, .. } => {
                if try_remove_rejecting(alternatives, &char, edge, behind, ctx.max) {
                    ctx.signal();
                }
            }
            Element::Quantifier { alternatives, max, .. } if *max == 1.0 => {
                if try_remove_rejecting(alternatives, &char, edge, behind, ctx.max) {
                    ctx.signal();
                }
            }
            _ => {}
        }
    }
}

/// `findNextParent`: the first group or quantifier from `start`, past zero-length elements.
fn next_parent(elements: &[Element], start: isize, step: isize) -> Option<usize> {
    let mut index = start;
    while in_range(elements.len(), index) {
        let at = position(elements.len(), index);
        match &elements[at] {
            element if zero_length(element) => {}
            Element::Quantifier { .. } | Element::Alternation { .. } => return Some(at),
            _ => return None,
        }
        index += step;
    }
    None
}
