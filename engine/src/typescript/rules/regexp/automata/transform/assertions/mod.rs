//! refa's assertion transformers: `removeUnnecessaryAssertions` (assertions that always accept or always reject where
//! they stand) and `applyAssertions` (assertions merged into the characters and groups next to them).
mod adjacent;
mod apply;
mod into;
mod loops;
mod moves;

use super::Ctx;
use super::analysis::{
    alternatives_length_range, alternatives_potentially_empty, has_inner_assertion, potentially_empty,
};
use super::first::{Look, after, of_alternatives, to_look};
use super::util::{first_index, in_range, position, single_character, try_remove_rejecting};
use crate::typescript::rules::regexp::automata::Fail;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

#[derive(Clone, Copy, PartialEq)]
enum Verdict {
    Accept,
    Reject,
    Depends,
}

fn verdicts(negate: bool) -> (Verdict, Verdict) {
    if negate {
        (Verdict::Reject, Verdict::Accept)
    } else {
        (Verdict::Accept, Verdict::Reject)
    }
}

/// `getTrivialResult`.
fn trivial(element: &Element) -> Verdict {
    let Element::Assertion {
        alternatives, negate, ..
    } = element
    else {
        return Verdict::Depends;
    };
    let (accept, reject) = verdicts(*negate);
    if alternatives.is_empty() {
        reject
    } else if alternatives_potentially_empty(alternatives) {
        accept
    } else {
        Verdict::Depends
    }
}

/// `getTrivialResultWithAfter`.
fn with_after(element: &mut Element, after: &Look, ctx: &mut Ctx) -> Verdict {
    let Element::Assertion {
        alternatives,
        behind,
        negate,
        ..
    } = element
    else {
        return Verdict::Depends;
    };
    let (accept, reject) = verdicts(*negate);
    if try_remove_rejecting(alternatives, &after.char, after.edge, *behind, ctx.max) {
        ctx.signal();
        if alternatives.is_empty() {
            return reject;
        }
    }
    if after.edge {
        return Verdict::Depends;
    }
    let first = of_alternatives(alternatives, *behind, ctx.max);
    if first.empty {
        return Verdict::Depends;
    }
    if after.char.is_disjoint_with(&first.char) {
        return reject;
    }
    if !has_inner_assertion(alternatives)
        && alternatives_length_range(alternatives).is_some_and(|(_, high)| high == 1.0)
        && first.exact
        && after.char.is_subset_of(&first.char)
    {
        return accept;
    }
    Verdict::Depends
}

/// `removeTrivialAssertions` with `getTrivialResult`.
fn remove_trivial(elements: &mut Vec<Element>, ctx: &mut Ctx) {
    let mut index = 0;
    while index < elements.len() {
        match trivial(&elements[index]) {
            Verdict::Accept if matches!(elements[index], Element::Assertion { .. }) => {
                ctx.signal();
                elements.remove(index);
                continue;
            }
            Verdict::Reject => {
                ctx.signal();
                *elements = vec![Element::Alternation {
                    alternatives: Vec::new(),
                    source: (0, 0),
                }];
                break;
            }
            _ => {}
        }
        index += 1;
    }
}

/// `removeUnnecessaryAssertions`' `onConcatenation`.
pub fn unnecessary_concat(elements: &mut Vec<Element>, ctx: &mut Ctx) {
    remove_trivial(elements, ctx);
    adjacent::remove_adjacent(elements, false, ctx);
    adjacent::remove_adjacent(elements, true, ctx);
}

/// `removeUnnecessaryAssertions`' `onAssertion`: `removeDeadBranches` and `removeEdgeAssertion`.
pub fn unnecessary_assertion(element: &mut Element, ctx: &mut Ctx) {
    let Element::Assertion {
        alternatives,
        behind,
        negate,
        ..
    } = element
    else {
        return;
    };
    let backward = !*behind;
    for concat in alternatives.iter_mut() {
        remove_dead(concat, backward, ctx);
    }
    if alternatives.len() != 2 {
        return;
    }
    let character = alternatives
        .iter()
        .position(|concat| matches!(concat.elements.as_slice(), [Element::Class { .. }]));
    let edge = alternatives.iter().position(|concat| match concat.elements.as_slice() {
        [
            Element::Assertion {
                alternatives: inner,
                behind: kind,
                negate: true,
                ..
            },
        ] => {
            *kind == *behind
                && single_character(inner)
                    .is_some_and(crate::typescript::rules::regexp::analysis::chars::CharSet::is_all)
        }
        _ => false,
    });
    let (Some(_), Some(edge)) = (character, edge) else {
        return;
    };
    ctx.signal();
    alternatives.remove(edge);
    if let [Element::Class { chars, .. }] = alternatives[0].elements.as_mut_slice() {
        *chars = chars.negate();
    }
    *negate = !*negate;
}

fn remove_dead(concat: &mut Concat, backward: bool, ctx: &mut Ctx) {
    let index = first_index(backward);
    while in_range(concat.elements.len(), index) {
        let at = position(concat.elements.len(), index);
        if potentially_empty(&concat.elements[at]) {
            ctx.signal();
            concat.elements.remove(at);
            continue;
        }
        match &mut concat.elements[at] {
            Element::Quantifier { min, max, lazy, .. } if *min != *max => {
                ctx.signal();
                *max = *min;
                *lazy = false;
            }
            Element::Alternation { alternatives, .. } => {
                for inner in alternatives.iter_mut() {
                    remove_dead(inner, backward, ctx);
                }
            }
            _ => {}
        }
        break;
    }
}

/// `removeUnnecessaryAssertions`' `onExpression`: every concatenation, innermost first, loses the assertions that
/// the characters around them decide.
pub fn unnecessary_expression(root: &mut [Concat], ctx: &mut Ctx) {
    let mut steps = Vec::new();
    for alternative in 0..root.len() {
        walk(root, &mut steps, alternative, ctx);
    }
}

fn concat_mut<'t>(root: &'t mut [Concat], steps: &[(usize, usize)], alternative: usize) -> &'t mut Concat {
    let mut alternatives = root;
    for (at, element) in steps {
        alternatives = match alternatives[*at].elements[*element].alternatives_mut() {
            Some(inner) => inner.as_mut_slice(),
            None => unreachable!("a path step names a parent element"),
        };
    }
    &mut alternatives[alternative]
}

fn walk(root: &mut [Concat], steps: &mut Vec<(usize, usize)>, alternative: usize, ctx: &mut Ctx) {
    let len = concat_mut(root, steps, alternative).elements.len();
    for element in 0..len {
        let count = concat_mut(root, steps, alternative).elements[element]
            .alternatives()
            .map_or(0, Vec::len);
        steps.push((alternative, element));
        for inner in 0..count {
            walk(root, steps, inner, ctx);
        }
        steps.pop();
    }
    let mut index = 0;
    while index < concat_mut(root, steps, alternative).elements.len() {
        let verdict = analyze(root, steps, alternative, index, ctx);
        let concat = concat_mut(root, steps, alternative);
        if !matches!(concat.elements[index], Element::Assertion { .. }) {
            index += 1;
            continue;
        }
        match verdict {
            Verdict::Accept => {
                ctx.signal();
                concat.elements.remove(index);
                continue;
            }
            Verdict::Reject => {
                ctx.signal();
                concat.elements = vec![Element::Alternation {
                    alternatives: Vec::new(),
                    source: (0, 0),
                }];
                break;
            }
            Verdict::Depends => index += 1,
        }
    }
}

/// `analyzeAssertion` of the element at `index`.
fn analyze(root: &mut [Concat], steps: &[(usize, usize)], alternative: usize, index: usize, ctx: &mut Ctx) -> Verdict {
    let concat = concat_mut(root, steps, alternative);
    let Element::Assertion { behind, .. } = concat.elements[index] else {
        return Verdict::Depends;
    };
    let first = trivial(&concat.elements[index]);
    if first != Verdict::Depends {
        return first;
    }
    let step: isize = if behind { 1 } else { -1 };
    let mut at = index as isize + step;
    while at >= 0 && (at as usize) < concat.elements.len() {
        let look = match &concat.elements[at as usize] {
            Element::Assertion {
                behind: kind,
                negate,
                alternatives,
                ..
            } => {
                if *kind != behind || *negate {
                    at += step;
                    continue;
                }
                to_look(&of_alternatives(alternatives, behind, ctx.max))
            }
            _ => break,
        };
        if with_after(&mut concat.elements[index], &look, ctx) != Verdict::Depends {
            return first;
        }
        at += step;
    }
    let mut path = steps.to_vec();
    path.push((alternative, index));
    let look = after(root, &path, behind, ctx.max);
    with_after(&mut concat_mut(root, steps, alternative).elements[index], &look, ctx)
}

/// `applyAssertions`' `onConcatenation`.
pub fn apply(concat: &mut Concat, ctx: &mut Ctx) -> Result<(), Fail> {
    let elements = &mut concat.elements;
    for behind in [false, true] {
        moves::single_character_assertion(elements, behind, ctx);
    }
    for behind in [false, true] {
        loops::out_of_loop(elements, behind, ctx);
    }
    for behind in [false, true] {
        loops::rewrite_loop(elements, behind, ctx);
    }
    for behind in [false, true] {
        into::assertion_into_alternation(elements, behind, ctx);
    }
    for behind in [false, true] {
        apply::one_character(elements, behind, ctx)?;
    }
    for behind in [false, true] {
        moves::remove_rejected_branches(concat, behind, ctx);
    }
    for behind in [false, true] {
        into::character_into_alternation(&mut concat.elements, behind, ctx);
    }
    Ok(())
}
