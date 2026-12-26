//! The loop parts of refa's `applyAssertions`: `moveAssertionOutsideLoop` (a one-character assertion at the end of a
//! loop's only alternative moves out of the loop) and `rewriteLoopAssertion` (an alternative of an infinite loop that
//! ends with an assertion is unrolled so that the assertion sits outside the loop).
use super::super::Ctx;
use super::super::analysis::{alternatives_always_consume, concat_length_range, count_nodes, max_depth, zero_length};
use super::super::first::{Look, of_concat, to_look};
use super::super::util::{first_index, in_range, increment, position, single_character};
use super::apply::directed;
use super::moves::is_kind;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element, Span};

/// `getAssertion`: the position of the assertion at the far end of the alternative (past zero-length elements).
fn ending(concat: &Concat, behind: bool, words: bool) -> Option<usize> {
    let backward = !behind;
    let step = increment(backward);
    let mut index = first_index(backward);
    while in_range(concat.elements.len(), index) {
        let at = position(concat.elements.len(), index);
        let element = &concat.elements[at];
        if let Element::Assertion { alternatives, .. } = element
            && is_kind(element, behind)
            && (single_character(alternatives).is_some() || (words && single_word(alternatives)))
        {
            return Some(at);
        }
        if !zero_length(element) {
            return None;
        }
        index += step;
    }
    None
}

fn single_word(alternatives: &[Concat]) -> bool {
    matches!(alternatives, [single] if single.elements.len() >= 2
        && single.elements.iter().all(|element| matches!(element, Element::Class { .. })))
}

/// `moveAssertionOutsideLoop`.
pub fn out_of_loop(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) {
    let mut index = 0;
    while index < elements.len() {
        let at = match &elements[index] {
            Element::Quantifier { alternatives, max, .. }
                if alternatives.len() == 1 && *max >= 2.0 && alternatives_always_consume(alternatives) =>
            {
                ending(&alternatives[0], behind, false)
            }
            _ => None,
        };
        let Some(at) = at else {
            index += 1;
            continue;
        };
        let Element::Quantifier {
            alternatives,
            min,
            max,
            lazy,
            source,
        } = &mut elements[index]
        else {
            break;
        };
        let alternative = &mut alternatives[0];
        let assertion = alternative.elements[at].clone();
        let (asserted, negate) = match &assertion {
            Element::Assertion {
                alternatives, negate, ..
            } => (single_character(alternatives).cloned(), *negate),
            _ => (None, false),
        };
        let asserted = asserted.map_or_else(
            || CharSet::empty(0),
            |chars| if negate { chars.negate() } else { chars },
        );
        let first = of_concat(alternative, behind, ctx.max);
        let accepting = !first.empty && first.char.is_subset_of(&asserted);
        let original = *min;
        if *min == 0.0 {
            *min = 1.0;
        }
        ctx.signal();
        alternative.elements.remove(at);
        let (lazy, source) = (*lazy, *source);
        let replacement = if accepting {
            let quantifier = elements[index].clone();
            directed(behind, vec![quantifier, assertion])
        } else {
            let prefix = alternative.elements.clone();
            if behind {
                alternative.elements.push(assertion.clone());
            } else {
                alternative.elements.insert(0, assertion.clone());
            }
            *min -= 1.0;
            *max -= 1.0;
            let quantifier = elements[index].clone();
            if behind {
                [vec![assertion], vec![quantifier], prefix].concat()
            } else {
                [prefix, vec![quantifier], vec![assertion]].concat()
            }
        };
        let replacement = if original == 0.0 {
            let inner = vec![Concat {
                elements: replacement,
                source,
            }];
            vec![Element::Quantifier {
                alternatives: inner,
                min: 0.0,
                max: 1.0,
                lazy,
                source,
            }]
        } else {
            replacement
        };
        elements.splice(index..=index, replacement);
        index += 1;
    }
}

struct Prefix {
    chars: Vec<CharSet>,
    after: Look,
}

fn prefix_of(concat: &Concat, backward: bool, max: u32) -> Prefix {
    let classes = |element: &Element| match element {
        Element::Class { chars, .. } => Some(chars.clone()),
        _ => None,
    };
    let chars: Vec<CharSet> = if backward {
        concat.elements.iter().rev().map_while(classes).collect()
    } else {
        concat.elements.iter().map_while(classes).collect()
    };
    let len = concat.elements.len();
    let rest = if backward {
        &concat.elements[..len - chars.len()]
    } else {
        &concat.elements[chars.len()..]
    };
    let rest = Concat {
        elements: rest.to_vec(),
        source: concat.source,
    };
    Prefix {
        chars,
        after: to_look(&of_concat(&rest, backward, max)),
    }
}

fn disjoint(one: &Prefix, other: &Prefix) -> bool {
    let shared = one.chars.len().min(other.chars.len());
    if (0..shared).any(|at| one.chars[at].is_disjoint_with(&other.chars[at])) {
        return true;
    }
    let look = |prefix: &Prefix| match prefix.chars.get(shared) {
        Some(char) => Look {
            char: char.clone(),
            edge: false,
            exact: true,
        },
        None => prefix.after.clone(),
    };
    let (one, other) = (look(one), look(other));
    !(one.edge && other.edge) && one.char.is_disjoint_with(&other.char)
}

fn can_reorder(concat: &Concat, others: &[Concat], max: u32) -> bool {
    let range = concat_length_range(concat);
    others.iter().all(|other| {
        if let Some((low, high)) = range
            && low == high
            && let Some((other_low, other_high)) = concat_length_range(other)
            && other_low == other_high
            && low == other_low
        {
            return true;
        }
        disjoint(&prefix_of(concat, false, max), &prefix_of(other, false, max))
            && disjoint(&prefix_of(concat, true, max), &prefix_of(other, true, max))
    })
}

/// `alternativesToElement`.
fn alternatives_to_element(mut alternatives: Vec<Concat>, source: Span) -> Element {
    if alternatives.len() == 1 && alternatives[0].elements.len() == 1 {
        return alternatives[0].elements.remove(0);
    }
    Element::Alternation { alternatives, source }
}

/// `concatToElement`.
fn concat_to_element(concat: Concat) -> Element {
    if concat.elements.len() == 1 {
        return concat.elements.into_iter().next().unwrap_or(Element::Unknown {
            id: String::new(),
            source: (0, 0),
        });
    }
    let source = concat.source;
    Element::Alternation {
        alternatives: vec![concat],
        source,
    }
}

/// The alternative of the loop to rewrite, whether it goes first, and the position of its assertion.
fn chosen(alternatives: &[Concat], behind: bool, max: u32) -> Option<(usize, bool, usize)> {
    if let Some(at) = ending(&alternatives[0], behind, true) {
        return Some((0, true, at));
    }
    let last = alternatives.len() - 1;
    if let Some(at) = ending(&alternatives[last], behind, true) {
        return Some((last, false, at));
    }
    for index in 1..last {
        let Some(at) = ending(&alternatives[index], behind, true) else {
            continue;
        };
        if can_reorder(&alternatives[index], &alternatives[..index], max) {
            return Some((index, true, at));
        }
        if can_reorder(&alternatives[index], &alternatives[index + 1..], max) {
            return Some((index, false, at));
        }
    }
    None
}

/// `rewriteLoopAssertion`.
pub fn rewrite_loop(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) {
    let mut index = 0;
    while index < elements.len() {
        let quantifier = &elements[index];
        let found = match quantifier {
            Element::Quantifier { alternatives, max, .. }
                if alternatives.len() >= 2
                    && *max == f64::INFINITY
                    && alternatives_always_consume(alternatives)
                    && max_depth(quantifier) <= 20
                    && count_nodes(quantifier) <= 100 =>
            {
                chosen(alternatives, behind, ctx.max)
            }
            _ => None,
        };
        let Some((chosen_at, first, at)) = found else {
            index += 1;
            continue;
        };
        ctx.signal();
        let Element::Quantifier {
            alternatives,
            min,
            lazy,
            source,
            ..
        } = &mut elements[index]
        else {
            break;
        };
        let (lazy, source) = (*lazy, *source);
        let mut unrolled = Vec::new();
        if *min > 0.0 {
            let mut copy = Element::Quantifier {
                alternatives: alternatives.clone(),
                min: *min,
                max: *min,
                lazy: false,
                source,
            };
            if let Element::Quantifier { .. } = &mut copy {
                unrolled.push(copy);
            }
            *min = 0.0;
        }
        let rest: Vec<Concat> = alternatives
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != chosen_at)
            .map(|(_, concat)| concat.clone())
            .collect();
        let assertion = alternatives[chosen_at].elements.remove(at);
        let b = alternatives[chosen_at].clone();
        let a_concat = Concat {
            elements: directed(
                behind,
                vec![assertion.clone(), alternatives_to_element(rest.clone(), source)],
            ),
            source,
        };
        let mut b_with = b.clone();
        if behind {
            b_with.elements.push(assertion.clone());
        } else {
            b_with.elements.insert(0, assertion.clone());
        }
        let b_star = Element::Quantifier {
            alternatives: vec![b_with],
            min: 0.0,
            max: f64::INFINITY,
            lazy,
            source,
        };
        let inner = Concat {
            elements: directed(
                behind,
                vec![
                    concat_to_element(b.clone()),
                    b_star.clone(),
                    concat_to_element(a_concat),
                ],
            ),
            source,
        };
        let loop_alternatives = if first {
            [vec![inner], rest].concat()
        } else {
            [rest, vec![inner]].concat()
        };
        let prefix = Element::Quantifier {
            alternatives: loop_alternatives,
            min: 0.0,
            max: f64::INFINITY,
            lazy,
            source,
        };
        let tail = Concat {
            elements: directed(behind, vec![concat_to_element(b), b_star, assertion]),
            source,
        };
        let suffix = Element::Quantifier {
            alternatives: vec![tail],
            min: 0.0,
            max: 1.0,
            lazy,
            source,
        };
        unrolled.push(prefix);
        unrolled.push(suffix);
        elements.splice(index..=index, directed(behind, unrolled));
        index += 1;
    }
}
