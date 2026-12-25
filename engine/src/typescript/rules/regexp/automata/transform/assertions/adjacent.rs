//! `removeAdjacentAssertions` of refa's `removeUnnecessaryAssertions`: of negated one-character lookarounds next to
//! each other, the one the other implies goes, also inside the groups next to them. The signed indexes walk the list
//! as refa walks it, from the end where they are negative.
use super::super::Ctx;
use super::super::util::{first_index, in_range, increment, position, single_character};
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// The characters of a negated one-character assertion of the given kind.
fn negated_char(element: &Element, behind: bool) -> Option<CharSet> {
    match element {
        Element::Assertion {
            alternatives,
            behind: kind,
            negate: true,
            ..
        } if *kind == behind => single_character(alternatives).cloned(),
        _ => None,
    }
}

fn at(elements: &[Element], index: isize) -> &Element {
    &elements[position(elements.len(), index)]
}

fn is_group(element: &Element) -> bool {
    match element {
        Element::Alternation { .. } => true,
        Element::Quantifier { max, .. } => *max == 1.0,
        _ => false,
    }
}

pub fn remove_adjacent(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) {
    if elements.len() < 2 {
        return;
    }
    let backward = behind;
    let step = increment(backward);
    let mut index = first_index(backward);
    while in_range(elements.len(), index) {
        let Some(char) = negated_char(at(elements, index), behind) else {
            index += step;
            continue;
        };
        let mut removed = false;
        let mut other = index + step;
        while in_range(elements.len(), other) {
            let element = at(elements, other);
            if !matches!(element, Element::Assertion { .. }) {
                break;
            }
            if let Some(other_char) = negated_char(element, behind) {
                if other_char.is_subset_of(&char) {
                    ctx.signal();
                    let len = elements.len();
                    elements.remove(position(len, other));
                    other -= step;
                } else if other_char.is_superset_of(&char) {
                    ctx.signal();
                    removed = true;
                    let len = elements.len();
                    elements.remove(position(len, index));
                    index -= step;
                    break;
                }
            }
            other += step;
        }
        if !removed {
            nested_around(elements, index, step, backward, behind, &char, ctx);
            nested_around(elements, index, -step, !backward, behind, &char, ctx);
        }
        index += step;
    }
}

/// The scan from `index` in steps of `step` past assertions to a group, whose leading assertions are then pruned.
fn nested_around(
    elements: &mut [Element],
    index: isize,
    step: isize,
    backward: bool,
    behind: bool,
    char: &CharSet,
    ctx: &mut Ctx,
) {
    let mut other = index + step;
    while in_range(elements.len(), other) {
        let at = position(elements.len(), other);
        match &mut elements[at] {
            Element::Assertion { .. } => {}
            group if is_group(group) => {
                if let Some(alternatives) = group.alternatives_mut() {
                    remove_nested(alternatives, backward, behind, char, ctx);
                }
                break;
            }
            _ => break,
        }
        other += step;
    }
}

fn remove_nested(alternatives: &mut [Concat], backward: bool, behind: bool, char: &CharSet, ctx: &mut Ctx) {
    let step = increment(backward);
    for concat in alternatives {
        let elements = &mut concat.elements;
        let mut index = first_index(backward);
        while in_range(elements.len(), index) {
            let at = position(elements.len(), index);
            match &mut elements[at] {
                element @ Element::Assertion { .. } => {
                    if negated_char(element, behind).is_some_and(|inner| inner.is_subset_of(char)) {
                        ctx.signal();
                        elements.remove(at);
                        index -= step;
                    }
                }
                group if is_group(group) => {
                    if let Some(inner) = group.alternatives_mut() {
                        remove_nested(inner, backward, behind, char, ctx);
                    }
                    break;
                }
                _ => break,
            }
            index += step;
        }
    }
}
