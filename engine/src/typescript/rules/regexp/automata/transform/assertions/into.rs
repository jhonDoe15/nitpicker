//! The parts of refa's `applyAssertions` that move assertions and characters into the alternation next to them:
//! `moveCharacterIntoAlternation` and `moveAssertionIntoAlternation`.
use super::super::Ctx;
use super::super::analysis::{always_consumes, zero_length};
use super::super::first::{of_alternatives, of_concat, to_look};
use super::super::util::{filter_mut, first_index, in_range, increment, position, single_character};
use super::apply::{characters, convertible, directed, first_asserted, starts_with_convertible};
use super::moves::is_kind;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// `optionalQuantifierIntoAlternation`.
fn optional_into_alternation(element: Element) -> Element {
    let Element::Quantifier {
        mut alternatives,
        lazy,
        source,
        ..
    } = element
    else {
        return element;
    };
    let empty = Concat {
        elements: Vec::new(),
        source,
    };
    if lazy {
        alternatives.insert(0, empty);
    } else {
        alternatives.push(empty);
    }
    Element::Alternation { alternatives, source }
}

/// `getAssertion` of `moveCharacterIntoAlternation`: the assertion that ends the alternative, if it starts with a
/// convertible element.
fn ending_assertion(concat: &Concat, behind: bool) -> Option<&Element> {
    let index = if behind { 0 } else { -1 };
    if !in_range(concat.elements.len(), index) {
        return None;
    }
    let element = &concat.elements[position(concat.elements.len(), index)];
    (is_kind(element, behind) && starts_with_convertible(element)).then_some(element)
}

/// `moveCharacterIntoAlternation`.
pub fn character_into_alternation(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) {
    if elements.len() < 2 {
        return;
    }
    let step = increment(behind);
    let mut index = first_index(behind) + step;
    while in_range(elements.len(), index) {
        let char_at = position(elements.len(), index);
        let group_at = position(elements.len(), index - step);
        index += step;
        if !convertible(&elements[char_at]) {
            continue;
        }
        match &elements[group_at] {
            Element::Alternation { .. } => {}
            Element::Quantifier {
                alternatives, min, max, ..
            } if *min == 0.0
                && *max == 1.0
                && alternatives
                    .iter()
                    .any(|concat| ending_assertion(concat, behind).is_some()) =>
            {
                let quantifier = std::mem::replace(
                    &mut elements[group_at],
                    Element::Unknown {
                        id: String::new(),
                        source: (0, 0),
                    },
                );
                elements[group_at] = optional_into_alternation(quantifier);
                ctx.signal();
            }
            _ => continue,
        }
        let char = characters(&elements[char_at]);
        let Element::Alternation { alternatives, .. } = &mut elements[group_at] else {
            continue;
        };
        let mut appended: Vec<Option<CharSet>> = Vec::new();
        let mut any = false;
        filter_mut(alternatives, |concat, _| {
            let Some(assertion) = ending_assertion(concat, behind) else {
                appended.push(None);
                return true;
            };
            if let Some(asserted) = first_asserted(assertion) {
                if asserted.is_disjoint_with(&char) {
                    ctx.signal();
                    return false;
                }
                if let Element::Assertion {
                    alternatives: inner, ..
                } = assertion
                    && single_character(inner).is_some()
                {
                    ctx.signal();
                    let at = position(concat.elements.len(), if behind { 0 } else { -1 });
                    concat.elements.remove(at);
                    any |= !char.is_subset_of(&asserted);
                    appended.push((!char.is_subset_of(&asserted)).then(|| asserted.intersect(&char)));
                    return true;
                }
            }
            any = true;
            appended.push(None);
            true
        });
        if !any {
            continue;
        }
        ctx.signal();
        for (concat, chars) in alternatives.iter_mut().zip(appended) {
            let class = Element::Class {
                chars: chars.unwrap_or_else(|| char.clone()),
                source: (0, 0),
            };
            if behind {
                concat.elements.insert(0, class);
            } else {
                concat.elements.push(class);
            }
        }
        match &mut elements[char_at] {
            Element::Quantifier { min, max, .. } => {
                *min -= 1.0;
                *max -= 1.0;
            }
            _ => {
                elements.remove(char_at);
            }
        }
    }
}

/// `moveAssertionIntoAlternation`.
pub fn assertion_into_alternation(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) {
    if elements.len() < 2 {
        return;
    }
    let step = increment(behind);
    let mut index = first_index(behind) + step;
    while in_range(elements.len(), index) {
        let assertion_at = position(elements.len(), index - step);
        let group_at = position(elements.len(), index);
        index += step;
        if !is_kind(&elements[assertion_at], behind) {
            continue;
        }
        let assertion = elements[assertion_at].clone();
        let alternation_at = match &mut elements[group_at] {
            element @ Element::Alternation { .. } if !zero_length(element) => {
                ctx.signal();
                elements.remove(assertion_at);
                if assertion_at < group_at {
                    group_at - 1
                } else {
                    group_at
                }
            }
            element @ Element::Quantifier { .. } if splits(element) => {
                let Element::Quantifier {
                    alternatives,
                    min,
                    max,
                    source,
                    ..
                } = element
                else {
                    continue;
                };
                *min -= 1.0;
                *max -= 1.0;
                let alternation = Element::Alternation {
                    alternatives: alternatives.clone(),
                    source: *source,
                };
                let quantifier = elements.remove(group_at);
                let replacement = directed(behind, vec![alternation, quantifier]);
                elements.splice(group_at..group_at, replacement);
                ctx.signal();
                let assertion_now = if assertion_at > group_at {
                    assertion_at + 1
                } else {
                    assertion_at
                };
                elements.remove(assertion_now);
                let alternation_now = if behind { group_at + 1 } else { group_at };
                if assertion_now < alternation_now {
                    alternation_now - 1
                } else {
                    alternation_now
                }
            }
            Element::Quantifier {
                alternatives, min, max, ..
            } if *min == 0.0 && *max == 1.0 && single_character(alternatives).is_none() => {
                let quantifier = std::mem::replace(
                    &mut elements[group_at],
                    Element::Unknown {
                        id: String::new(),
                        source: (0, 0),
                    },
                );
                elements[group_at] = optional_into_alternation(quantifier);
                ctx.signal();
                elements.remove(assertion_at);
                if assertion_at < group_at {
                    group_at - 1
                } else {
                    group_at
                }
            }
            _ => continue,
        };
        let Element::Assertion {
            alternatives: inner,
            negate,
            ..
        } = &assertion
        else {
            continue;
        };
        let (asserted, complete) = match single_character(inner) {
            Some(raw) => (Some(if *negate { raw.negate() } else { raw.clone() }), true),
            None if !*negate => {
                let look = to_look(&of_alternatives(inner, behind, ctx.max));
                if look.edge {
                    (None, false)
                } else {
                    (Some(look.char), true)
                }
            }
            None => (None, false),
        };
        let Some(alternatives) = elements[alternation_at].alternatives_mut() else {
            continue;
        };
        filter_mut(alternatives, |concat, _| {
            if let Some(asserted) = &asserted {
                let first = of_concat(concat, behind, ctx.max);
                if !first.empty {
                    if first.char.is_disjoint_with(asserted) {
                        return false;
                    }
                    if complete && first.char.is_subset_of(asserted) {
                        return true;
                    }
                }
            }
            if behind {
                concat.elements.push(assertion.clone());
            } else {
                concat.elements.insert(0, assertion.clone());
            }
            true
        });
    }
}

/// A quantifier `moveAssertionIntoAlternation` splits into one alternation and the rest of the loop.
fn splits(element: &Element) -> bool {
    match element {
        Element::Quantifier { alternatives, min, .. } => {
            *min >= 1.0 && always_consumes(element) && single_character(alternatives).is_none()
        }
        _ => false,
    }
}
