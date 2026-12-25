//! `applyOneCharacter` of refa's `applyAssertions`: an assertion followed by a character (or a quantified one) is
//! applied to that character (`assertCharacter`).
use super::super::Ctx;
use super::super::analysis::{trivially_accepting, zero_length};
use super::super::util::{first_index, in_range, increment, position, single_character, try_remove_rejecting};
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::Fail;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// `isCharConvertible`: a character class, or a quantifier of at least one of a single character class.
pub fn convertible(element: &Element) -> bool {
    match element {
        Element::Class { .. } => true,
        Element::Quantifier { alternatives, min, .. } => *min >= 1.0 && single_character(alternatives).is_some(),
        _ => false,
    }
}

/// `getCharacters` of a convertible element.
pub fn characters(element: &Element) -> CharSet {
    match element {
        Element::Class { chars, .. } => chars.clone(),
        Element::Quantifier { alternatives, .. } => single_character(alternatives)
            .cloned()
            .unwrap_or_else(|| CharSet::empty(0)),
        _ => CharSet::empty(0),
    }
}

/// `startsWithCharConvertible` of an assertion.
pub fn starts_with_convertible(element: &Element) -> bool {
    let Element::Assertion {
        alternatives, behind, ..
    } = element
    else {
        return false;
    };
    let [single] = alternatives.as_slice() else {
        return false;
    };
    first_of(single, *behind).is_some_and(convertible)
}

/// `getFirstAssertedCharacter` of an assertion that starts with a convertible element.
pub fn first_asserted(element: &Element) -> Option<CharSet> {
    let Element::Assertion {
        alternatives,
        behind,
        negate,
        ..
    } = element
    else {
        return None;
    };
    if *negate && single_character(alternatives).is_none() {
        return None;
    }
    let chars = characters(first_of(&alternatives[0], *behind)?);
    Some(if *negate { chars.negate() } else { chars })
}

fn first_of(concat: &Concat, backward: bool) -> Option<&Element> {
    let index = first_index(backward);
    in_range(concat.elements.len(), index).then(|| &concat.elements[position(concat.elements.len(), index)])
}

/// `withDirection`.
pub fn directed(backward: bool, mut elements: Vec<Element>) -> Vec<Element> {
    if backward {
        elements.reverse();
    }
    elements
}

fn class(chars: CharSet) -> Element {
    Element::Class { chars, source: (0, 0) }
}

/// Takes one character off the convertible element at the start of the alternative, returning its characters.
fn take_first(concat: &mut Concat, backward: bool) -> Option<CharSet> {
    let at = position(concat.elements.len(), first_index(backward));
    if concat.elements.is_empty() || !convertible(&concat.elements[at]) {
        return None;
    }
    let chars = characters(&concat.elements[at]);
    match &mut concat.elements[at] {
        Element::Quantifier { min, max, .. } => {
            *min -= 1.0;
            *max -= 1.0;
        }
        _ => {
            concat.elements.remove(at);
        }
    }
    Some(chars)
}

/// `assertCharacter`: the elements that replace the assertion and the character, if the assertion applies.
fn assert_character(assertion: &mut Element, char: &mut CharSet, ctx: &mut Ctx) -> Result<Option<Vec<Element>>, Fail> {
    let Element::Assertion {
        alternatives,
        behind,
        negate,
        source,
    } = assertion
    else {
        return Ok(None);
    };
    let (backward, negate, source) = (*behind, *negate, *source);
    if try_remove_rejecting(alternatives, char, false, backward, ctx.max) {
        ctx.signal();
    }
    if !negate {
        if alternatives.len() != 1 {
            return Ok(None);
        }
        let Some(first) = take_first(&mut alternatives[0], backward) else {
            return Ok(None);
        };
        ctx.signal();
        let intersection = first.intersect(char);
        if intersection.is_empty() {
            return Err(Fail::Thrown);
        }
        ctx.signal();
        *char = intersection;
        return Ok(Some(directed(backward, vec![class(char.clone()), assertion.clone()])));
    }
    let before = alternatives.len();
    alternatives.retain(|concat| match concat.elements.as_slice() {
        [Element::Class { chars, .. }] => {
            *char = char.without(chars);
            ctx.signal();
            false
        }
        _ => true,
    });
    if alternatives.len() != before {
        ctx.signal();
        return Ok(Some(directed(backward, vec![assertion.clone(), class(char.clone())])));
    }
    for index in 0..alternatives.len() {
        let Some(first) = take_first(&mut alternatives[index], backward) else {
            continue;
        };
        ctx.signal();
        let mut out = Vec::new();
        if alternatives.len() != 1 {
            let others: Vec<Concat> = alternatives
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != index)
                .map(|(_, concat)| concat.clone())
                .collect();
            out.push(Element::Assertion {
                alternatives: others,
                behind: backward,
                negate: true,
                source,
            });
        }
        if first.is_superset_of(char) {
            out.push(class(char.clone()));
            out.push(assertion.clone());
            return Ok(Some(directed(backward, out)));
        }
        let intersection = first.intersect(char);
        if intersection.is_empty() {
            return Err(Fail::Thrown);
        }
        ctx.signal();
        *char = char.without(&first);
        let asserted = Concat {
            elements: directed(backward, vec![class(intersection), assertion.clone()]),
            source: (0, 0),
        };
        let plain = Concat {
            elements: vec![class(char.clone())],
            source: (0, 0),
        };
        out.push(Element::Alternation {
            alternatives: vec![plain, asserted],
            source: (0, 0),
        });
        return Ok(Some(directed(backward, out)));
    }
    Ok(None)
}

/// `applyOneCharacter`.
pub fn one_character(elements: &mut Vec<Element>, behind: bool, ctx: &mut Ctx) -> Result<(), Fail> {
    if elements.len() < 2 {
        return Ok(());
    }
    let backward = behind;
    let step = increment(backward);
    let mut index = first_index(backward);
    while in_range(elements.len(), index) {
        let at = position(elements.len(), index);
        if !matches!(&elements[at], Element::Assertion { behind: kind, .. } if *kind == behind) {
            index += step;
            continue;
        }
        let Some(target) = next_convertible(elements, index + step, step) else {
            index += step;
            continue;
        };
        let mut char = characters(&elements[target]);
        match assert_character(&mut elements[at], &mut char, ctx)? {
            None => {
                if trivially_accepting(&elements[at]) {
                    ctx.signal();
                    elements.remove(at);
                    index -= step;
                }
            }
            Some(result) => {
                ctx.signal();
                elements.remove(at);
                index -= step;
                let target = if target > at { target - 1 } else { target };
                let mut result: Vec<Element> = result
                    .into_iter()
                    .filter(|element| !trivially_accepting(element))
                    .collect();
                let replaced = elements.remove(target);
                if let Element::Quantifier { .. } = replaced {
                    let mut quantifier = replaced;
                    if let Element::Quantifier { min, max, .. } = &mut quantifier {
                        *min -= 1.0;
                        *max -= 1.0;
                    }
                    if backward {
                        result.insert(0, quantifier);
                    } else {
                        result.push(quantifier);
                    }
                }
                elements.splice(target..target, result);
            }
        }
        index += step;
    }
    Ok(())
}

/// `findNextCharConvertible`: the position of the first convertible element from `start`, past zero-length ones.
fn next_convertible(elements: &[Element], start: isize, step: isize) -> Option<usize> {
    let mut index = start;
    while in_range(elements.len(), index) {
        let at = position(elements.len(), index);
        if convertible(&elements[at]) {
            return Some(at);
        }
        if !zero_length(&elements[at]) {
            return None;
        }
        index += step;
    }
    None
}
