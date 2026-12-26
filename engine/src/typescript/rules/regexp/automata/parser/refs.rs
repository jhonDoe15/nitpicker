//! Backreferences in refa's parser: a backreference to a group that only matches one word becomes that word, and a
//! group with at most 100 words whose backreferences always follow it becomes one alternative per word.
use super::words::{LogicalChar, Source, Word, at_most};
use super::{Backreferences, Context, Made, Parser, joined};
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::analysis::matches_backward;
use crate::typescript::rules::regexp::ast::{Id, Kind};
use crate::typescript::rules::regexp::automata::Fail;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element, Span};
use std::rc::Rc;

impl Parser<'_> {
    pub(super) fn backreference(&mut self, id: Id, context: &Context) -> Result<Made, Fail> {
        if !self.can_reach_group(id) {
            return Ok(Made::EmptyConcat);
        }
        let group = *self.pattern.node(id).resolved.first().ok_or(Fail::Refused)?;
        let resolved = match context.resolved.get(&group) {
            Some(word) => Some(word.clone()),
            None => self.constant_group(group, context)?,
        };
        if let Some(word) = resolved {
            if word.is_empty() {
                return Ok(Made::EmptyConcat);
            }
            if self.always_after_group(id) {
                return self.word_element(self.span(id), &word, context);
            }
        }
        match context.backreferences {
            Backreferences::Throw => Err(Fail::Thrown),
            Backreferences::Unknown => self.unknown(id, context),
        }
    }

    /// `_constantResolveGroup`: the one word the group matches, the empty word when it matches none, `None` when it
    /// matches more. Kept per group for the parser's life, as refa keeps it.
    fn constant_group(&mut self, group: Id, context: &Context) -> Result<Option<Word>, Fail> {
        if let Some(known) = self.constant.get(&group) {
            return Ok(known.clone());
        }
        let inner = Context {
            backreferences: Backreferences::Unknown,
            simplify: true,
            ..context.clone()
        };
        let mut expression = self.expression(group, &inner)?;
        without_lookarounds(&mut expression.alternatives, true);
        without_lookarounds(&mut expression.alternatives, false);
        let folding = self.env.folding;
        let result = match at_most(&Source::Alternatives(&expression.alternatives), folding, 1) {
            Ok(mut words) => Some(words.pop().unwrap_or_default()),
            Err(Fail::Refused) => return Err(Fail::Refused),
            Err(Fail::Thrown) => None,
        };
        self.constant.insert(group, result.clone());
        Ok(result)
    }

    /// `_variableResolveGroup`: the group and the elements after it up to its last backreference, once per word.
    pub(super) fn resolve_group(
        &mut self,
        group: Id,
        made: &Element,
        after: &[Id],
        context: &Context,
    ) -> Result<(Element, usize), Fail> {
        let parent = self.pattern.parent(group).ok_or(Fail::Thrown)?;
        if self.references_under(group, parent).is_empty() {
            return Err(Fail::Thrown);
        }
        let words = at_most(&Source::Element(made), self.env.folding, super::MAX_BACKREFERENCE_WORDS)?;
        if words.is_empty() {
            return Err(Fail::Thrown);
        }
        let affected = self.affected_length(group, after)?.min(after.len());
        let slice = &after[..affected];
        let source = self.span(group);
        let mut alternatives = Vec::new();
        for word in words {
            let mut resolved = (*context.resolved).clone();
            resolved.insert(group, word.clone());
            let inner = Context {
                resolved: Rc::new(resolved),
                ..context.clone()
            };
            let Some(rest) = self.elements(slice, &inner)? else {
                continue;
            };
            let mut elements = Vec::new();
            if let Made::Node(element) = self.word_element(source, &word, context)? {
                elements.push(element);
            }
            elements.extend(rest);
            if context.backward {
                elements.reverse();
            }
            context.node()?;
            alternatives.push(Concat {
                elements: joined(elements, context),
                source,
            });
        }
        context.node()?;
        Ok((Element::Alternation { alternatives, source }, affected))
    }

    /// `_affectedSliceLength`: how many of the elements after the group its backreferences reach, through the
    /// groups among them that are affected in turn.
    fn affected_length(&self, group: Id, slice: &[Id]) -> Result<usize, Fail> {
        let parent = self.pattern.parent(group).ok_or(Fail::Thrown)?;
        let mut targets = Vec::new();
        for reference in self.references_under(group, parent) {
            let mut at = reference;
            loop {
                match self.pattern.parent(at) {
                    Some(above) if above == parent => break,
                    Some(above) => at = above,
                    None => return Err(Fail::Thrown),
                }
            }
            targets.push(at);
        }
        let end = slice.iter().rposition(|id| targets.contains(id)).ok_or(Fail::Thrown)?;
        let mut right = end;
        for (index, id) in slice.iter().enumerate().take(end + 1) {
            if self.pattern.node(*id).kind == Kind::CapturingGroup {
                right = right.max(index + 1 + self.affected_length(*id, &slice[index + 1..])?);
            }
        }
        Ok(right + 1)
    }

    /// `_wordToElement`.
    fn word_element(&self, source: Span, word: &Word, context: &Context) -> Result<Made, Fail> {
        let set = |char: &LogicalChar| match char {
            LogicalChar::Set(set) => Ok(set.clone()),
            LogicalChar::Char(code) if *code > self.max => Err(Fail::Thrown),
            LogicalChar::Char(code) => Ok(CharSet::of_chars(self.max, [*code])),
        };
        match word.as_slice() {
            [] => Ok(Made::EmptyConcat),
            [only] => {
                context.node()?;
                Ok(Made::Node(Element::Class {
                    chars: set(only)?,
                    source,
                }))
            }
            _ => {
                context.node()?;
                let mut elements = Vec::new();
                for char in word {
                    context.node()?;
                    elements.push(Element::Class {
                        chars: set(char)?,
                        source,
                    });
                }
                context.node()?;
                Ok(Made::Node(Element::Alternation {
                    alternatives: vec![Concat { elements, source }],
                    source,
                }))
            }
        }
    }

    /// The backreferences to the group that always come after it and sit below `under`.
    fn references_under(&self, group: Id, under: Id) -> Vec<Id> {
        (0..self.pattern.nodes.len())
            .filter(|id| {
                let node = self.pattern.node(*id);
                node.kind == Kind::Backreference && node.resolved.first() == Some(&group)
            })
            .filter(|id| self.can_reach_group(*id) && self.always_after_group(*id))
            .filter(|id| self.pattern.ancestors(*id).any(|ancestor| ancestor == under))
            .collect()
    }

    /// `somePathToBackreference`.
    fn can_reach_group(&self, reference: Id) -> bool {
        self.follows(reference, false)
    }

    /// `backreferenceAlwaysAfterGroup`.
    fn always_after_group(&self, reference: Id) -> bool {
        self.follows(reference, true)
    }

    fn follows(&self, reference: Id, always: bool) -> bool {
        let pattern = self.pattern;
        let Some(group) = pattern.node(reference).resolved.first().copied() else {
            return false;
        };
        if pattern.ancestors(reference).any(|ancestor| ancestor == group) {
            return false;
        }
        let mut at = group;
        loop {
            let Some(parent) = pattern.parent(at) else { return false };
            match pattern.node(parent).kind {
                Kind::Alternative => {
                    let elements = pattern.children(parent);
                    let index = elements.iter().position(|id| *id == at).unwrap_or(0);
                    let next = if matches_backward(pattern, at) {
                        &elements[..index]
                    } else {
                        &elements[index + 1..]
                    };
                    if next.iter().any(|id| pattern.descendants(*id).contains(&reference)) {
                        return true;
                    }
                    let Some(holder) = pattern.parent(parent) else {
                        return false;
                    };
                    if pattern.node(holder).kind == Kind::Pattern || (always && pattern.children(holder).len() > 1) {
                        return false;
                    }
                    at = holder;
                }
                Kind::Quantifier => {
                    if always && pattern.node(parent).min == 0.0 {
                        return false;
                    }
                    at = parent;
                }
                _ => return false,
            }
        }
    }
}

/// `removeLeadingLookbehinds` (`leading`) and `removeTrailingLookaheads`, then `removeDuplicateEmptyAlternative`.
fn without_lookarounds(alternatives: &mut Vec<Concat>, leading: bool) {
    for alternative in alternatives.iter_mut() {
        // Leading elements are counted and drained once after the scan: removing them one by one shifts the rest.
        let mut dropped = 0;
        loop {
            let next = if leading {
                alternative.elements.get_mut(dropped)
            } else {
                alternative.elements.last_mut()
            };
            let Some(element) = next else { break };
            let remove = match element {
                Element::Assertion { behind, .. } => *behind == leading,
                Element::Alternation { alternatives, .. } | Element::Quantifier { alternatives, .. } => {
                    without_lookarounds(alternatives, leading);
                    alternatives.len() == 1 && alternatives[0].elements.is_empty()
                }
                _ => false,
            };
            if !remove {
                break;
            }
            if leading {
                dropped += 1;
            } else {
                alternative.elements.pop();
            }
        }
        alternative.elements.drain(..dropped);
    }
    let mut seen_empty = false;
    alternatives.retain(|alternative| {
        if !alternative.elements.is_empty() {
            return true;
        }
        let keep = !seen_empty;
        seen_empty = true;
        keep
    });
}
