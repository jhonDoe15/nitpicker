//! `canSimplifyQuantifier` of eslint-plugin-regexp: whether `A{n,m}` can become `A{n}` because the quantifiers
//! right before it already absorb every extra `A`, and which quantifiers those are.
use crate::typescript::rules::regexp::analysis::cache::Analysis;
use crate::typescript::rules::regexp::analysis::{
    is_empty, is_potentially_zero_length, is_zero_length, matches_backward,
};
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::automata::can_absorb;
use crate::typescript::rules::regexp::automata::parser::Parser;
use crate::typescript::rules::regexp::checks::quantifiers::{Quant, quant_text};
use std::cell::RefCell;

fn contains_assertions(analysis: &Analysis, id: Id) -> bool {
    analysis
        .pattern
        .descendants(id)
        .any(|at| matches!(analysis.pattern.node(at).kind, Kind::Assertion(_)))
}

/// `isNonFinite`: some quantifier outside lookarounds repeats a consuming element without bound.
fn is_non_finite(analysis: &Analysis, id: Id) -> bool {
    let pattern = analysis.pattern;
    let node = pattern.node(id);
    if node.kind == Kind::Quantifier
        && node.max.is_infinite()
        && !is_zero_length(pattern, node.children[0], analysis.flags)
    {
        return true;
    }
    !matches!(node.kind, Kind::Assertion(_)) && node.children.iter().any(|child| is_non_finite(analysis, *child))
}

/// The answer of `everyMaybe`: all true, one false, or the items left unknown.
enum Every {
    Known(bool),
    Maybe(Vec<Id>),
}

fn every_maybe(items: &[Id], mut test: impl FnMut(Id) -> Option<bool>) -> Every {
    let mut maybe = Vec::new();
    for item in items {
        match test(*item) {
            Some(false) => return Every::Known(false),
            None => maybe.push(*item),
            Some(true) => {}
        }
    }
    if maybe.is_empty() {
        Every::Known(true)
    } else {
        Every::Maybe(maybe)
    }
}

struct Simplify<'a, 'p, 'q> {
    analysis: &'a Analysis<'p>,
    parser: &'a RefCell<Parser<'q>>,
    quantifier: Id,
    backward: bool,
}

impl Simplify<'_, '_, '_> {
    /// `canAbsorbElementFast`: whether `Q = QE*`, from the characters alone.
    fn fast(&self, quantifier: Id, element: Id) -> Option<bool> {
        let analysis = self.analysis;
        let node = analysis.pattern.node(quantifier);
        if !node.greedy || !is_non_finite(analysis, quantifier) {
            return Some(false);
        }
        let (q_chars, q_exact) = analysis.consumed_chars(node.children[0]);
        let (e_chars, e_exact) = analysis.consumed_chars(element);
        if q_chars.is_disjoint_with(&e_chars) || (e_exact && !e_chars.without(&q_chars).is_empty()) {
            return Some(false);
        }
        if contains_assertions(analysis, quantifier) || contains_assertions(analysis, element) {
            return None;
        }
        if matches!(
            analysis.pattern.node(node.children[0]).kind,
            Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_)
        ) {
            if !node.max.is_infinite() {
                return Some(false);
            }
            if q_exact && q_chars.is_superset_of(&e_chars) {
                return Some(true);
            }
        }
        None
    }

    /// `canAbsorbElementFormal`: refa compares the minimal automata of `Q` and `QE?`.
    fn formal(&self, quantifier: Id, element: Id) -> Option<bool> {
        if contains_assertions(self.analysis, quantifier) || contains_assertions(self.analysis, element) {
            return None;
        }
        can_absorb(&mut self.parser.borrow_mut(), quantifier, element).unwrap_or_else(|_| {
            self.analysis.refused.set(true);
            None
        })
    }

    fn absorb(&self, initial: Vec<Id>, depth: usize) -> Option<Vec<Id>> {
        if endless(self.analysis, depth) {
            return None;
        }
        let preceding = self.without_target(initial, 0)?;
        let mut dependencies = preceding.clone();
        let element = self.analysis.pattern.node(self.quantifier).children[0];
        let fast = match every_maybe(&preceding, |at| self.fast(at, element)) {
            Every::Known(known) => return known.then_some(dependencies),
            Every::Maybe(maybe) => maybe,
        };
        let formal = match every_maybe(&fast, |at| self.formal(at, element)) {
            Every::Known(known) => return known.then_some(dependencies),
            Every::Maybe(maybe) => maybe,
        };
        for quantifier in formal {
            let parts = self.tails_of_quantifier(quantifier)?;
            dependencies.extend(self.absorb(parts, depth + 1)?);
        }
        Some(dependencies)
    }

    /// `splitQuantifierIntoTails`.
    fn tails_of_quantifier(&self, quantifier: Id) -> Option<Vec<Id>> {
        if is_potentially_zero_length(self.analysis.pattern, quantifier, self.analysis.flags) {
            return None;
        }
        tails(
            self.analysis,
            self.analysis.pattern.node(quantifier).children[0],
            self.backward,
            0,
        )
    }

    /// `removeTargetQuantifier`.
    fn without_target(&self, quantifiers: Vec<Id>, depth: usize) -> Option<Vec<Id>> {
        if endless(self.analysis, depth) {
            return None;
        }
        let mut result = Vec::new();
        for quantifier in quantifiers {
            if self.analysis.pattern.descendants(quantifier).contains(&self.quantifier) {
                let inner = self.tails_of_quantifier(quantifier)?;
                result.extend(self.without_target(inner, depth + 1)?);
            } else {
                result.push(quantifier);
            }
        }
        Some(result)
    }
}

/// `unionQuantifiers`.
fn union(sets: Vec<Option<Vec<Id>>>) -> Option<Vec<Id>> {
    let mut result: Vec<Id> = Vec::new();
    for set in sets {
        for id in set? {
            if !result.contains(&id) {
                result.push(id);
            }
        }
    }
    (!result.is_empty()).then_some(result)
}

/// Whether the walk between tails and preceding quantifiers went round in a loop, as it does for `(a?|)*`, where the
/// plugin overflows its stack and the file goes back to ESLint.
fn endless(analysis: &Analysis, depth: usize) -> bool {
    let endless = analysis.refused.get() || depth > 2 * analysis.pattern.nodes.len() + 2;
    if endless {
        analysis.refused.set(true);
    }
    endless
}

/// `getTailQuantifiers`: the quantifiers always at the end of the element.
fn tails(analysis: &Analysis, id: Id, backward: bool, depth: usize) -> Option<Vec<Id>> {
    if endless(analysis, depth) {
        return None;
    }
    let pattern = analysis.pattern;
    let node = pattern.node(id);
    match node.kind {
        Kind::Quantifier => Some(vec![id]),
        Kind::Group | Kind::CapturingGroup => {
            let alternatives = node.children.iter();
            union(
                alternatives
                    .map(|alternative| tails(analysis, *alternative, backward, depth + 1))
                    .collect(),
            )
        }
        Kind::Alternative => {
            let mut elements = node.children.clone();
            if !backward {
                elements.reverse();
            }
            for element in elements {
                if is_empty(pattern, element, analysis.flags) {
                    continue;
                }
                return (pattern.node(element).kind == Kind::Quantifier).then(|| vec![element]);
            }
            let parent = pattern.parent(id)?;
            if matches!(pattern.node(parent).kind, Kind::Pattern | Kind::Assertion(_)) {
                return None;
            }
            preceding(analysis, parent, backward, depth + 1)
        }
        _ => None,
    }
}

/// `getPrecedingQuantifiers`: the quantifiers always right before the element.
fn preceding(analysis: &Analysis, id: Id, backward: bool, depth: usize) -> Option<Vec<Id>> {
    if endless(analysis, depth) {
        return None;
    }
    let pattern = analysis.pattern;
    let parent = pattern.parent(id)?;
    let held = pattern.node(parent);
    if held.kind == Kind::Quantifier {
        if held.max == 0.0 {
            return None;
        }
        if held.max == 1.0 {
            return preceding(analysis, parent, backward, depth + 1);
        }
        let before = preceding(analysis, parent, backward, depth + 1);
        return union(vec![before, tails(analysis, held.children[0], backward, depth + 1)]);
    }
    if held.kind != Kind::Alternative {
        return None;
    }
    let elements = &held.children;
    let index = elements.iter().position(|at| *at == id).unwrap_or(0);
    let before: Vec<Id> = if backward {
        elements[index + 1..].to_vec()
    } else {
        elements[..index].iter().rev().copied().collect()
    };
    for element in before {
        if is_empty(pattern, element, analysis.flags) {
            continue;
        }
        return tails(analysis, element, backward, depth + 1);
    }
    let holder = pattern.parent(parent)?;
    if pattern.node(holder).kind == Kind::Pattern {
        return None;
    }
    preceding(analysis, holder, backward, depth + 1)
}

/// `canSimplifyQuantifier`: the quantifiers that make the quantifier's extra repetitions useless, `None` when it
/// cannot be simplified.
pub fn can_simplify(analysis: &Analysis, parser: &RefCell<Parser>, quantifier: Id) -> Option<Vec<Id>> {
    let pattern = analysis.pattern;
    let node = pattern.node(quantifier);
    if node.min == node.max
        || is_zero_length(pattern, quantifier, analysis.flags)
        || contains_assertions(analysis, quantifier)
    {
        return None;
    }
    let backward = matches_backward(pattern, quantifier);
    let initial = preceding(analysis, quantifier, backward, 0)?;
    Simplify {
        analysis,
        parser,
        quantifier,
        backward,
    }
    .absorb(initial, 0)
}

/// The replacement `fixSimplifyQuantifier` writes for the quantifier.
pub fn replacement(analysis: &Analysis, quantifier: Id) -> Option<String> {
    let pattern = analysis.pattern;
    let node = pattern.node(quantifier);
    let element = pattern.raw(node.children[0])?;
    Some(match node.min {
        0.0 => String::new(),
        1.0 => element,
        min => {
            element
                + &quant_text(Quant {
                    min,
                    max: min,
                    greedy: Some(true),
                })
        }
    })
}
