//! `getLengthRange` and `getConsumedChars` of regexp-ast-analysis.
use super::cache::Analysis;
use super::chars::CharSet;
use super::{is_empty_backreference, is_strict_backreference};
use crate::typescript::rules::regexp::ast::{Id, Kind};

const ZERO: (f64, f64) = (0.0, 0.0);
const ONE: (f64, f64) = (1.0, 1.0);

impl Analysis<'_> {
    /// `getLengthRange` of a list of alternatives.
    pub fn length_range_of(&self, alternatives: &[Id]) -> (f64, f64) {
        let ranges = alternatives.iter().map(|alternative| self.length_range(*alternative));
        ranges.fold((f64::INFINITY, 0.0), |(low, high), (min, max)| {
            (low.min(min), high.max(max))
        })
    }

    fn set_length(&self, id: Id) -> (f64, f64) {
        self.set(id).length_range().unwrap_or(ONE)
    }

    /// `getLengthRange` of an element: the fewest and most characters it can consume.
    pub fn length_range(&self, id: Id) -> (f64, f64) {
        let pattern = self.pattern;
        let node = pattern.node(id);
        match node.kind {
            Kind::Assertion(_) => ZERO,
            Kind::Character | Kind::CharacterClassRange => ONE,
            Kind::CharacterSet(_) => {
                if node.strings {
                    self.set_length(id)
                } else {
                    ONE
                }
            }
            Kind::CharacterClass if !node.unicode_sets || node.negate || node.children.is_empty() => ONE,
            Kind::CharacterClass => self.length_range_of(&node.children),
            Kind::ExpressionCharacterClass => {
                if node.negate {
                    ONE
                } else {
                    self.length_range(node.children[0])
                }
            }
            Kind::ClassIntersection | Kind::ClassSubtraction => self.set_length(id),
            Kind::StringAlternative => (node.children.len() as f64, node.children.len() as f64),
            Kind::Quantifier => {
                if node.max == 0.0 {
                    return ZERO;
                }
                let (min, max) = self.length_range(node.children[0]);
                if max == 0.0 {
                    ZERO
                } else {
                    (min * node.min, max * node.max)
                }
            }
            Kind::Alternative => node
                .children
                .iter()
                .map(|child| self.length_range(*child))
                .fold(ZERO, |(low, high), (min, max)| (low + min, high + max)),
            Kind::CapturingGroup | Kind::Group | Kind::ClassStringDisjunction => self.length_range_of(&node.children),
            Kind::Backreference => {
                if is_empty_backreference(pattern, id, self.flags) {
                    return ZERO;
                }
                let (min, max) = self.length_range(node.resolved[0]);
                if min > 0.0 && !is_strict_backreference(pattern, id) {
                    (0.0, max)
                } else {
                    (min, max)
                }
            }
            Kind::Pattern => self.length_range_of(&node.children),
        }
    }

    /// `getConsumedChars`: every character the element may consume, and whether all of them can be.
    pub fn consumed_chars(&self, id: Id) -> (CharSet, bool) {
        let mut sets = Vec::new();
        let mut exact = true;
        self.collect_consumed(id, &mut sets, &mut exact);
        (sets.iter().fold(self.empty(), |union, set| union.union(set)), exact)
    }

    fn collect_consumed(&self, id: Id, sets: &mut Vec<CharSet>, exact: &mut bool) {
        let pattern = self.pattern;
        let node = pattern.node(id);
        match node.kind {
            Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass => {
                let set = self.set(id);
                sets.push(set.chars.clone());
                if !set.words.is_empty() {
                    let chars = set
                        .word_sets()
                        .into_iter()
                        .flatten()
                        .fold(self.empty(), |union, set| union.union(&set));
                    sets.push(chars);
                }
                *exact = *exact && !set.is_empty();
                return;
            }
            Kind::Backreference if !is_empty_backreference(pattern, id, self.flags) => {
                let (chars, inner) = self.consumed_chars(node.resolved[0]);
                *exact = *exact && inner && chars.size() < 2;
                sets.push(chars);
                return;
            }
            Kind::Assertion(_) => {
                *exact = false;
                return;
            }
            _ => {}
        }
        for child in &node.children {
            self.collect_consumed(*child, sets, exact);
        }
    }
}
