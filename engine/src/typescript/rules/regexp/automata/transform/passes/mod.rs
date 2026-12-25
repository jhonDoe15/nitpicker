//! refa's small transformers as `simplify({ ignoreAmbiguity: true, ignoreOrder: true })` sets them up: `inline`,
//! `removeDeadBranches`, `unionCharacters`, `sortAssertions`, `nestedQuantifiers` and `moveUpEmpty`.
pub mod factor;
pub mod merge;

use super::Ctx;
use super::analysis::{concat_empty, concat_potentially_empty};
use super::util::{filter_mut, try_inline_assertions};
use crate::typescript::rules::regexp::automata::tree::{Concat, Element, Span};

/// `inline`'s `onConcatenation`.
pub fn inline_concat(elements: &mut Vec<Element>, ctx: &mut Ctx) {
    let mut index = 0;
    while index < elements.len() {
        match &mut elements[index] {
            Element::Alternation { alternatives, .. } if alternatives.len() == 1 => {
                let inner = std::mem::take(&mut alternatives[0].elements);
                elements.splice(index..=index, inner);
                ctx.signal();
                continue;
            }
            Element::Quantifier { max, .. } if *max == 0.0 => {
                elements.remove(index);
                ctx.signal();
                continue;
            }
            Element::Quantifier {
                alternatives,
                min,
                max,
                source,
                ..
            } if *min == 1.0 && *max == 1.0 => {
                if alternatives.len() == 1 {
                    let inner = std::mem::take(&mut alternatives[0].elements);
                    elements.splice(index..=index, inner);
                    ctx.signal();
                    continue;
                }
                let alternation = Element::Alternation {
                    alternatives: std::mem::take(alternatives),
                    source: *source,
                };
                elements[index] = alternation;
                ctx.signal();
            }
            _ => {}
        }
        index += 1;
    }
}

/// `inline`'s `onParent`.
pub fn inline_parent(alternatives: &mut Vec<Concat>, ctx: &mut Ctx) {
    let mut index = 0;
    while index < alternatives.len() {
        if let [
            Element::Alternation {
                alternatives: inner, ..
            },
        ] = alternatives[index].elements.as_mut_slice()
        {
            let inner = std::mem::take(inner);
            alternatives.splice(index..=index, inner);
            ctx.signal();
            continue;
        }
        index += 1;
    }
}

/// `inline`'s `onAssertion`.
pub fn inline_assertion(element: &mut Element, ctx: &mut Ctx) {
    let Element::Assertion {
        alternatives,
        behind,
        negate,
        ..
    } = element
    else {
        return;
    };
    inline_parent(alternatives, ctx);
    if let [single] = alternatives.as_mut_slice()
        && let [
            Element::Assertion {
                alternatives: inner,
                behind: inner_behind,
                negate: inner_negate,
                ..
            },
        ] = single.elements.as_mut_slice()
    {
        *behind = *inner_behind;
        *negate = *negate != *inner_negate;
        *alternatives = std::mem::take(inner);
        ctx.signal();
        return;
    }
    if try_inline_assertions(alternatives, *behind) {
        ctx.signal();
    }
}

fn is_dead(element: &Element) -> bool {
    match element {
        Element::Alternation { alternatives, .. } => alternatives.iter().all(concat_dead),
        Element::Assertion { .. } | Element::Unknown { .. } => false,
        Element::Class { chars, .. } => chars.is_empty(),
        Element::Quantifier { alternatives, min, .. } => *min > 0.0 && alternatives.iter().all(concat_dead),
    }
}

fn concat_dead(concat: &Concat) -> bool {
    concat.elements.len() == 1 && is_dead(&concat.elements[0])
}

/// `removeDeadBranches`' `onConcatenation`.
pub fn dead_concat(elements: &mut Vec<Element>, ctx: &mut Ctx) {
    let mut dead = None;
    let mut index = 0;
    while index < elements.len() && dead.is_none() {
        match &elements[index] {
            Element::Quantifier { alternatives, min, .. } => {
                if alternatives.iter().all(concat_dead) {
                    if *min == 0.0 {
                        elements.remove(index);
                        ctx.signal();
                        continue;
                    }
                    dead = Some(index);
                }
            }
            other if is_dead(other) => dead = Some(index),
            _ => {}
        }
        index += 1;
    }
    if let Some(at) = dead
        && elements.len() > 1
    {
        let kept = elements.swap_remove(at);
        *elements = vec![kept];
        ctx.signal();
    }
}

/// `removeDeadBranches`' `onParent`.
pub fn dead_parent(alternatives: &mut Vec<Concat>, ctx: &mut Ctx) {
    let before = alternatives.len();
    alternatives.retain(|concat| !concat_dead(concat));
    if alternatives.len() != before {
        ctx.signal();
    }
}

/// `unionCharacters` without order or ambiguity: every single-character alternative joins the first one.
pub fn union_characters(alternatives: &mut Vec<Concat>, ctx: &mut Ctx) {
    if alternatives.len() < 2 {
        return;
    }
    let mut main: Option<usize> = None;
    let mut index = 0;
    while index < alternatives.len() {
        let single = match alternatives[index].elements.as_slice() {
            [Element::Class { chars, .. }] => Some(chars.clone()),
            _ => None,
        };
        match (single, main) {
            (Some(_), None) => main = Some(index),
            (Some(chars), Some(at)) => {
                ctx.signal();
                if let [Element::Class { chars: main_chars, .. }] = alternatives[at].elements.as_mut_slice() {
                    *main_chars = main_chars.union(&chars);
                }
                alternatives.remove(index);
                continue;
            }
            (None, _) => {}
        }
        index += 1;
    }
}

/// `sortAssertions`: in each run of assertions, lookbehinds before lookaheads, refa's selection sort.
pub fn sort_assertions(elements: &mut [Element], ctx: &mut Ctx) {
    let mut start = 0;
    while start < elements.len() {
        let mut end = start;
        while end < elements.len() && matches!(elements[end], Element::Assertion { .. }) {
            end += 1;
        }
        if end - start > 1 && selection_sort(&mut elements[start..end]) {
            ctx.signal();
        }
        start = end.max(start + 1);
    }
}

fn ahead(element: &Element) -> bool {
    matches!(element, Element::Assertion { behind: false, .. })
}

fn selection_sort(run: &mut [Element]) -> bool {
    let mut changed = false;
    for at in 0..run.len().saturating_sub(1) {
        let mut least = at;
        for other in at + 1..run.len() {
            if !ahead(&run[other]) && ahead(&run[least]) {
                least = other;
            }
        }
        if least != at {
            changed = true;
            run.swap(least, at);
        }
    }
    changed
}

/// `nestedQuantifiers` with ambiguity and order ignored.
pub fn nested_quantifiers(element: &mut Element, ctx: &mut Ctx) {
    let Element::Quantifier {
        alternatives, min, max, ..
    } = element
    else {
        return;
    };
    if *max == 0.0 {
        return;
    }
    if alternatives.len() == 1 {
        let [
            Element::Quantifier {
                alternatives: inner,
                min: a,
                max: b,
                ..
            },
        ] = alternatives[0].elements.as_mut_slice()
        else {
            return;
        };
        if *b == 0.0 {
            return;
        }
        let (a, b, c, d) = (*a, *b, *min, *max);
        let combine = if b == f64::INFINITY && c == 0.0 {
            a <= 1.0
        } else {
            c == d || b * c + 1.0 >= a * (c + 1.0)
        };
        if combine {
            ctx.signal();
            *min = a * c;
            *max = b * d;
            *alternatives = std::mem::take(inner);
        }
        return;
    }
    let parent = (*min, *max);
    for concat in alternatives.iter_mut() {
        if let [Element::Quantifier { min, max, .. }] = concat.elements.as_mut_slice() {
            if *max == 0.0 {
                continue;
            }
            if *min == 0.0 && parent.0 == 0.0 {
                ctx.signal();
                *min = 1.0;
            }
            if *max > 1.0 && parent.1 == f64::INFINITY && *min <= 1.0 {
                ctx.signal();
                *max = 1.0;
            }
        }
    }
}

/// `moveUpEmpty`'s `onParent` with ambiguity and order ignored.
pub fn move_up_empty(alternatives: &mut Vec<Concat>, source: Span, ctx: &mut Ctx) {
    if alternatives.len() < 2 {
        return;
    }
    let mut mutated = false;
    let mut need_quantifier = true;
    filter_mut(alternatives, |concat, _| {
        if concat_empty(concat) {
            ctx.signal();
            mutated = true;
            return false;
        }
        if let [
            Element::Quantifier {
                alternatives: inner,
                min,
                max,
                ..
            },
        ] = concat.elements.as_mut_slice()
            && *min == 0.0
            && *max > 0.0
        {
            ctx.signal();
            mutated = true;
            *min = 1.0;
            if *max == 1.0 && inner.len() == 1 {
                let elements = std::mem::take(&mut inner[0].elements);
                concat.elements = elements;
            }
            return true;
        }
        if concat_potentially_empty(concat) {
            need_quantifier = false;
        }
        true
    });
    if mutated && need_quantifier {
        make_optional(alternatives, source);
    }
}

fn make_optional(alternatives: &mut Vec<Concat>, source: Span) {
    if alternatives.is_empty() {
        alternatives.push(Concat {
            elements: Vec::new(),
            source,
        });
        return;
    }
    if let [single] = alternatives.as_mut_slice()
        && let [Element::Quantifier { min, .. }] = single.elements.as_mut_slice()
        && *min == 1.0
    {
        *min = 0.0;
        return;
    }
    let copy = std::mem::take(alternatives);
    let quantifier = Element::Quantifier {
        alternatives: copy,
        min: 0.0,
        max: 1.0,
        lazy: false,
        source,
    };
    alternatives.push(Concat {
        elements: vec![quantifier],
        source,
    });
}
