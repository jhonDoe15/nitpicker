//! `getLongestPrefix` with the options `getDeterminismEqClasses` gives it (`includeAfter`, `looseGroups`): the
//! characters an alternative is sure to start with, a superset where it cannot be sure, and the one after it.
use super::super::cache::Analysis;
use super::super::chars::CharSet;
use super::super::first::{FirstConsumed, FirstLook};
use super::super::{is_empty_backreference, is_strict_backreference, is_zero_length};
use crate::typescript::rules::regexp::ast::{Id, Kind};

struct Prefix {
    chars: Vec<CharSet>,
    complete: bool,
}

const EMPTY_COMPLETE: Prefix = Prefix {
    chars: Vec::new(),
    complete: true,
};
const EMPTY_INCOMPLETE: Prefix = Prefix {
    chars: Vec::new(),
    complete: false,
};

/// The plugin throws where a quantifier that must consume has an inner prefix of no characters.
pub struct Thrown;

impl Analysis<'_> {
    /// `getLongestPrefix(alternative, direction, flags, { includeAfter: true, looseGroups: true })`.
    pub fn longest_prefix(&self, alternative: Id, backward: bool) -> Result<Vec<CharSet>, Thrown> {
        let Prefix { mut chars, complete } = self.alternative_prefix(alternative, backward, true)?;
        if let Some(empty) = chars.iter().position(CharSet::is_empty) {
            chars.truncate(empty);
            return Ok(chars);
        }
        if complete {
            chars.push(self.first_char_after_alternative(alternative, backward).char);
        }
        Ok(chars)
    }

    fn alternative_prefix(&self, alternative: Id, backward: bool, after: bool) -> Result<Prefix, Thrown> {
        let mut elements = self.pattern.children(alternative).to_vec();
        if backward {
            elements.reverse();
        }
        let mut chars = Vec::new();
        for element in elements {
            let inner = self.element_prefix(element, backward, after)?;
            chars.extend(inner.chars);
            if !inner.complete {
                return Ok(Prefix { chars, complete: false });
            }
        }
        Ok(Prefix { chars, complete: true })
    }

    fn element_prefix(&self, id: Id, backward: bool, after: bool) -> Result<Prefix, Thrown> {
        let node = self.pattern.node(id);
        Ok(match node.kind {
            Kind::Assertion(_) => EMPTY_COMPLETE,
            Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass => {
                let set = self.set(id);
                if set.words.is_empty() {
                    return Ok(Prefix {
                        chars: vec![set.chars.clone()],
                        complete: true,
                    });
                }
                let mut prefixes = Vec::new();
                if !set.chars.is_empty() {
                    prefixes.push(Prefix {
                        chars: vec![set.chars.clone()],
                        complete: true,
                    });
                }
                prefixes.extend(
                    set.word_sets()
                        .into_iter()
                        .map(|chars| Prefix { chars, complete: true }),
                );
                self.alternation_prefix(id, prefixes, backward, after)
            }
            Kind::CapturingGroup | Kind::Group => {
                let mut prefixes = Vec::new();
                for alternative in &node.children {
                    prefixes.push(self.alternative_prefix(*alternative, backward, after)?);
                }
                self.alternation_prefix(id, prefixes, backward, after)
            }
            Kind::Quantifier => self.quantifier_prefix(id, backward, after)?,
            Kind::Backreference => {
                if is_empty_backreference(self.pattern, id, self.flags) {
                    return Ok(EMPTY_COMPLETE);
                }
                if is_strict_backreference(self.pattern, id) {
                    return self.element_prefix(node.resolved[0], backward, false);
                }
                if !after {
                    return Ok(EMPTY_INCOMPLETE);
                }
                Prefix {
                    chars: vec![self.consumed_plus_after(id, backward).to_look().char],
                    complete: false,
                }
            }
            _ => EMPTY_COMPLETE,
        })
    }

    fn alternation_prefix(&self, element: Id, alternatives: Vec<Prefix>, backward: bool, after: bool) -> Prefix {
        if alternatives.len() == 1 {
            return alternatives.into_iter().next().unwrap_or(EMPTY_COMPLETE);
        }
        let mut chars = Vec::new();
        let mut complete = true;
        let mut index = 0;
        while complete {
            let mut sets: Vec<CharSet> = Vec::new();
            let mut end = false;
            for alternative in &alternatives {
                match alternative.chars.get(index) {
                    None => end = true,
                    Some(set) => {
                        sets.push(set.clone());
                        if index == alternative.chars.len() - 1 && !alternative.complete && after {
                            complete = false;
                        }
                    }
                }
            }
            if sets.is_empty() {
                break;
            }
            if end {
                complete = false;
                if !after {
                    break;
                }
                sets.push(self.first_char_after(element, backward).char);
            }
            let total = sets[1..].iter().fold(sets[0].clone(), |union, set| union.union(set));
            chars.push(total);
            index += 1;
        }
        Prefix { chars, complete }
    }

    fn quantifier_prefix(&self, id: Id, backward: bool, after: bool) -> Result<Prefix, Thrown> {
        if is_zero_length(self.pattern, id, self.flags) {
            return Ok(EMPTY_COMPLETE);
        }
        let node = self.pattern.node(id);
        if self.length_range(id).0 == 0.0 {
            if !after {
                return Ok(EMPTY_INCOMPLETE);
            }
            let look = self.consumed_plus_after(id, backward).to_look();
            return Ok(Prefix {
                chars: vec![look.char],
                complete: false,
            });
        }
        let inner = self.element_prefix(node.children[0], backward, after)?;
        if !inner.complete {
            return Ok(inner);
        }
        if inner.chars.is_empty() {
            return Err(Thrown);
        }
        let mut chars = Vec::new();
        let mut copies = 0.0;
        while copies < node.min {
            chars.extend(inner.chars.iter().cloned());
            if chars.len() > 1000 {
                return Ok(Prefix { chars, complete: false });
            }
            copies += 1.0;
        }
        if node.min == node.max {
            return Ok(Prefix { chars, complete: true });
        }
        if after {
            chars.push(self.first_char_after(id, backward).char.union(&inner.chars[0]));
        }
        Ok(Prefix { chars, complete: false })
    }

    /// `getFirstConsumedCharPlusAfter`.
    fn consumed_plus_after(&self, id: Id, backward: bool) -> FirstConsumed {
        let consumed = (*self.first_consumed(id, backward)).clone();
        if !consumed.empty() {
            return consumed;
        }
        let mut items = [consumed, self.first_consumed_after(id, backward)].into_iter();
        FirstConsumed::concat(|| items.next(), self.env.max)
    }

    /// `getFirstCharAfterAlternative`: after the last element that consumes, so that assertions inside count.
    fn first_char_after_alternative(&self, alternative: Id, backward: bool) -> FirstLook {
        let elements = self.pattern.children(alternative);
        let mut at = if backward { 0 } else { elements.len() as isize - 1 };
        let step: isize = if backward { -1 } else { 1 };
        while at >= 0
            && (at as usize) < elements.len()
            && is_zero_length(self.pattern, elements[at as usize], self.flags)
        {
            at -= step;
        }
        if at >= 0 && (at as usize) < elements.len() {
            return self.first_char_after(elements[at as usize], backward);
        }
        self.consumed_plus_after(alternative, backward).to_look()
    }
}
