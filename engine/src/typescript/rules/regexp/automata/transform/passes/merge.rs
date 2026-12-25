//! refa's `mergeWithQuantifier` with ambiguity and order ignored: an element next to a quantifier of itself joins the
//! quantifier, adjacent quantifiers of the same alternatives add up, and an infinite quantifier eats the optional
//! repeats of itself that follow it.
use crate::typescript::rules::regexp::automata::transform::Ctx;
use crate::typescript::rules::regexp::automata::transform::analysis::{equal, equal_alternatives, equal_to_quantified};
use crate::typescript::rules::regexp::automata::transform::util::filter_mut;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// `mergeWithQuantifier`'s `onConcatenation`.
pub fn merge_with_quantifier(elements: &mut Vec<Element>, ctx: &mut Ctx) {
    consume(elements, false, ctx);
    consume(elements, true, ctx);
    filter_mut(elements, |after, before| {
        let (
            Some(Element::Quantifier {
                alternatives: before_alternatives,
                min,
                max,
                ..
            }),
            Element::Quantifier {
                alternatives,
                min: after_min,
                max: after_max,
                ..
            },
        ) = (before, after)
        else {
            return true;
        };
        if equal_alternatives(before_alternatives, alternatives) {
            *min += *after_min;
            *max += *after_max;
            ctx.signal();
            return false;
        }
        true
    });
}

/// `consumeNonQuantifier`.
fn consume(elements: &mut Vec<Element>, backward: bool, ctx: &mut Ctx) {
    if backward {
        elements.reverse();
    }
    filter_mut(elements, |after, before| {
        if let Some(Element::Quantifier {
            alternatives, min, max, ..
        }) = before
            && equal_to_quantified(alternatives, after)
        {
            *min += 1.0;
            *max += 1.0;
            ctx.signal();
            return false;
        }
        true
    });
    let mut index = 0;
    while index < elements.len() {
        if repeats_after(elements, index, backward) {
            ctx.signal();
            let count = match &mut elements[index] {
                Element::Quantifier {
                    alternatives, min, max, ..
                } => {
                    *min += 1.0;
                    *max += 1.0;
                    alternatives[0].elements.len()
                }
                _ => 0,
            };
            elements.drain(index + 1..index + 1 + count);
            continue;
        }
        index += 1;
    }
    for index in 1..elements.len() {
        let (head, tail) = elements.split_at_mut(index);
        if let Element::Quantifier { alternatives, max, .. } = &head[index - 1] {
            eat_repeats(alternatives, *max, &mut tail[0], backward, ctx);
        }
    }
    if backward {
        elements.reverse();
    }
}

fn repeats_after(elements: &[Element], index: usize, backward: bool) -> bool {
    let Element::Quantifier { alternatives, .. } = &elements[index] else {
        return false;
    };
    let [single] = alternatives.as_slice() else {
        return false;
    };
    let len = single.elements.len();
    len >= 2
        && index + 1 + len <= elements.len()
        && single.elements.iter().enumerate().all(|(at, element)| {
            let at = if backward { len - 1 - at } else { at };
            equal(element, &elements[index + 1 + at])
        })
}

/// `consumeUsingInfiniteQuantifier`.
fn eat_repeats(quantified: &[Concat], max: f64, after: &mut Element, backward: bool, ctx: &mut Ctx) {
    if max != f64::INFINITY {
        return;
    }
    let alternatives = match after {
        Element::Alternation { alternatives, .. } => alternatives,
        Element::Quantifier { alternatives, max, .. } if *max == 1.0 => alternatives,
        _ => return,
    };
    for concat in alternatives {
        if concat.elements.is_empty() {
            continue;
        }
        let first = if backward { concat.elements.len() - 1 } else { 0 };
        match &mut concat.elements[first] {
            Element::Quantifier {
                alternatives, min, max, ..
            } if *max != *min && equal_alternatives(quantified, alternatives) => {
                *max = *min;
                if *max == 0.0 {
                    concat.elements.remove(first);
                }
                ctx.signal();
            }
            nested @ Element::Alternation { .. } => eat_repeats(quantified, max, nested, backward, ctx),
            nested @ Element::Quantifier { .. } if nested_max(nested) == 1.0 => {
                eat_repeats(quantified, max, nested, backward, ctx);
            }
            _ => {}
        }
    }
}

fn nested_max(element: &Element) -> f64 {
    match element {
        Element::Quantifier { max, .. } => *max,
        _ => 0.0,
    }
}
