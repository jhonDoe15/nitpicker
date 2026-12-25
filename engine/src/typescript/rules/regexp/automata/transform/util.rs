//! The helpers of refa's transformers: JavaScript's signed array indexes, `filterMut`, `tryInlineAssertions` and
//! `tryRemoveRejectingAssertionBranches`.
use super::analysis::{alternatives_length_range, alternatives_potentially_empty, has_inner_assertion, zero_length};
use super::first::of_alternatives;
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// `inRange(arr, i)` for a signed index.
pub fn in_range(len: usize, index: isize) -> bool {
    let len = len as isize;
    index < len && -index <= len
}

/// The position a signed index names: from the end when negative.
pub fn position(len: usize, index: isize) -> usize {
    if index < 0 {
        (len as isize + index) as usize
    } else {
        index as usize
    }
}

/// `firstIndexFor(direction)`.
pub fn first_index(backward: bool) -> isize {
    if backward { -1 } else { 0 }
}

/// `incrementFor(direction)`.
pub fn increment(backward: bool) -> isize {
    if backward { -1 } else { 1 }
}

/// `filterMut(items, (item, previousKept) => keep)`.
pub fn filter_mut<T>(items: &mut Vec<T>, mut keep: impl FnMut(&mut T, Option<&mut T>) -> bool) {
    let mut kept: Vec<T> = Vec::with_capacity(items.len());
    for mut item in items.drain(..) {
        if keep(&mut item, kept.last_mut()) {
            kept.push(item);
        }
    }
    *items = kept;
}

/// `isSingleCharacterParent`: one alternative of one character class.
pub fn single_character(alternatives: &[Concat]) -> Option<&CharSet> {
    match alternatives {
        [single] => match single.elements.as_slice() {
            [Element::Class { chars, .. }] => Some(chars),
            _ => None,
        },
        _ => None,
    }
}

/// `tryInlineAssertions`.
pub fn try_inline_assertions(alternatives: &mut [Concat], behind: bool) -> bool {
    let mut changed = false;
    for concat in alternatives {
        if try_inline_concat(&mut concat.elements, behind) {
            changed = true;
        }
    }
    changed
}

fn try_inline_concat(elements: &mut Vec<Element>, behind: bool) -> bool {
    if elements.is_empty() {
        return false;
    }
    let step: isize = if behind { 1 } else { -1 };
    let start: isize = if behind { 0 } else { -1 };
    let mut found = None;
    let mut index = start;
    while in_range(elements.len(), index) {
        let at = position(elements.len(), index);
        match &elements[at] {
            Element::Assertion {
                negate: false,
                behind: kind,
                ..
            } if *kind == behind => {
                found = Some(at);
                break;
            }
            element if !zero_length(element) => break,
            _ => {}
        }
        index += step;
    }
    let Some(at) = found else {
        let at = position(elements.len(), start);
        return match &mut elements[at] {
            Element::Alternation { alternatives, .. } => try_inline_assertions(alternatives, behind),
            Element::Quantifier { alternatives, max, .. } if *max == 1.0 => try_inline_assertions(alternatives, behind),
            _ => false,
        };
    };
    let Element::Assertion {
        mut alternatives,
        source,
        ..
    } = elements.remove(at)
    else {
        return false;
    };
    try_inline_assertions(&mut alternatives, behind);
    let inlined = if alternatives.len() == 1 {
        alternatives.pop().map(|concat| concat.elements).unwrap_or_default()
    } else {
        vec![Element::Alternation { alternatives, source }]
    };
    if behind {
        elements.splice(0..0, inlined);
    } else {
        elements.extend(inlined);
    }
    true
}

#[derive(PartialEq)]
enum Elimination {
    RemoveBranch,
    RemoveElement,
    Keep,
}

struct Rejecting<'c> {
    char: &'c CharSet,
    edge: bool,
    backward: bool,
    max: u32,
    changed: bool,
}

/// `tryRemoveRejectingAssertionBranches` of a parent's alternatives.
pub fn try_remove_rejecting(
    alternatives: &mut Vec<Concat>,
    char: &CharSet,
    edge: bool,
    backward: bool,
    max: u32,
) -> bool {
    let mut rejecting = Rejecting {
        char,
        edge,
        backward,
        max,
        changed: false,
    };
    rejecting.parent(alternatives);
    rejecting.changed
}

impl Rejecting<'_> {
    fn parent(&mut self, alternatives: &mut Vec<Concat>) {
        alternatives.retain_mut(|concat| self.keep(&mut concat.elements));
    }

    fn keep(&mut self, elements: &mut Vec<Element>) -> bool {
        let step = increment(self.backward);
        let mut index = first_index(self.backward);
        while in_range(elements.len(), index) {
            let at = position(elements.len(), index);
            match self.eliminate(&mut elements[at]) {
                Elimination::RemoveElement => {
                    self.changed = true;
                    elements.remove(at);
                    index -= step;
                }
                Elimination::RemoveBranch => {
                    self.changed = true;
                    return false;
                }
                Elimination::Keep => match &mut elements[at] {
                    Element::Assertion { .. } => {}
                    Element::Alternation { alternatives, .. } if alternatives.len() == 1 => {
                        self.inline(elements, at);
                        index -= step;
                    }
                    Element::Quantifier {
                        alternatives, min, max, ..
                    } if *min == 1.0 && *max == 1.0 && alternatives.len() == 1 => {
                        self.inline(elements, at);
                        index -= step;
                    }
                    _ => return true,
                },
            }
            index += step;
        }
        true
    }

    fn inline(&mut self, elements: &mut Vec<Element>, at: usize) {
        self.changed = true;
        let inner = match &mut elements[at] {
            Element::Alternation { alternatives, .. } | Element::Quantifier { alternatives, .. } => {
                std::mem::take(&mut alternatives[0].elements)
            }
            _ => Vec::new(),
        };
        elements.splice(at..=at, inner);
    }

    fn eliminate(&mut self, element: &mut Element) -> Elimination {
        match element {
            Element::Assertion {
                alternatives,
                behind,
                negate,
                ..
            } => {
                if self.edge && *negate {
                    return Elimination::Keep;
                }
                let (reject, accept) = if *negate {
                    (Elimination::RemoveElement, Elimination::RemoveBranch)
                } else {
                    (Elimination::RemoveBranch, Elimination::RemoveElement)
                };
                if alternatives.is_empty() {
                    return reject;
                }
                if alternatives_potentially_empty(alternatives) {
                    return accept;
                }
                if *behind != self.backward {
                    return Elimination::Keep;
                }
                self.parent(alternatives);
                if alternatives.is_empty() {
                    return reject;
                }
                let first = of_alternatives(alternatives, self.backward, self.max);
                if first.empty {
                    return Elimination::Keep;
                }
                if self.char.is_disjoint_with(&first.char) {
                    return reject;
                }
                if !has_inner_assertion(alternatives)
                    && alternatives_length_range(alternatives).is_some_and(|(_, high)| high == 1.0)
                    && first.exact
                    && self.char.is_subset_of(&first.char)
                {
                    return accept;
                }
                Elimination::Keep
            }
            Element::Alternation { alternatives, .. } => {
                self.parent(alternatives);
                if alternatives.is_empty() {
                    Elimination::RemoveBranch
                } else {
                    Elimination::Keep
                }
            }
            Element::Class { chars, .. } => {
                if chars.is_disjoint_with(self.char) {
                    Elimination::RemoveBranch
                } else {
                    Elimination::Keep
                }
            }
            Element::Quantifier {
                alternatives, min, max, ..
            } => {
                if *max == 0.0 {
                    return Elimination::RemoveElement;
                }
                let optional = if *min == 0.0 {
                    Elimination::RemoveElement
                } else {
                    Elimination::RemoveBranch
                };
                if *max == 1.0 {
                    self.parent(alternatives);
                    return if alternatives.is_empty() {
                        optional
                    } else {
                        Elimination::Keep
                    };
                }
                let first = of_alternatives(alternatives, self.backward, self.max);
                if !first.empty && first.char.is_disjoint_with(self.char) {
                    optional
                } else {
                    Elimination::Keep
                }
            }
            Element::Unknown { .. } => Elimination::Keep,
        }
    }
}
