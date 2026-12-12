//! Each kind of element as refa's parser makes it: assertions, character classes, groups, quantifiers.
use super::{Assertions, Context, Made, Parser};
use crate::typescript::rules::regexp::analysis::chars::{CharSet, element};
use crate::typescript::rules::regexp::ast::{Id, Kind, Look};
use crate::typescript::rules::regexp::automata::Fail;
use crate::typescript::rules::regexp::automata::tree::{Boundary, Concat, Element, Span, boundary, is_potentially_empty};

impl Parser<'_> {
    pub(super) fn element(&mut self, id: Id, context: &Context) -> Result<Made, Fail> {
        match self.pattern.node(id).kind {
            Kind::Assertion(look) => self.assertion(id, look, context),
            Kind::CapturingGroup | Kind::Group => self.group(id, context),
            Kind::Character | Kind::CharacterClass | Kind::CharacterSet(_) | Kind::ExpressionCharacterClass => {
                self.class(id, context)
            }
            Kind::Quantifier => self.quantifier(id, context),
            Kind::Backreference => self.backreference(id, context),
            _ => Err(Fail::Thrown),
        }
    }

    fn assertion(&mut self, id: Id, look: Look, context: &Context) -> Result<Made, Fail> {
        let source = self.span(id);
        match context.assertions {
            Assertions::Throw => Err(Fail::Thrown),
            Assertions::Disable => disabled(context, source),
            Assertions::Ignore if context.simplify => Ok(Made::EmptyConcat),
            Assertions::Ignore => {
                context.node()?;
                context.node()?;
                let alternatives = vec![Concat { elements: Vec::new(), source }];
                Ok(Made::Node(Element::Alternation { alternatives, source }))
            }
            Assertions::Unknown => self.unknown(id, context),
            Assertions::Parse => self.parse_assertion(id, look, context),
        }
    }

    fn parse_assertion(&mut self, id: Id, look: Look, context: &Context) -> Result<Made, Fail> {
        let source = self.span(id);
        let node = self.pattern.node(id);
        let negate = node.negate;
        let kind = match look {
            Look::Start => Boundary::Start,
            Look::End => Boundary::End,
            Look::Word => Boundary::Word { negate },
            Look::Lookahead | Look::Lookbehind => {
                context.node()?;
                let behind = look == Look::Lookbehind;
                let inner = Context { backward: behind, ..context.clone() };
                let alternatives = self.alternatives(&node.children.clone(), &inner)?;
                if context.simplify {
                    if alternatives.is_empty() {
                        return Ok(if negate { Made::EmptyConcat } else { Made::EmptySet });
                    }
                    if is_potentially_empty(&alternatives) {
                        return Ok(if negate { Made::EmptySet } else { Made::EmptyConcat });
                    }
                }
                return Ok(Made::Node(Element::Assertion { alternatives, behind, negate, source }));
            }
        };
        Ok(Made::Node(boundary(kind, self.flags.multiline, self.env, source)))
    }

    fn class(&mut self, id: Id, context: &Context) -> Result<Made, Fail> {
        let source = self.span(id);
        let set = element::unicode_set(self.pattern, id, self.flags).ok_or(Fail::Thrown)?;
        if set.words.is_empty() {
            if set.chars.is_empty() && context.simplify {
                return Ok(Made::EmptySet);
            }
            context.node()?;
            return Ok(Made::Node(Element::Class { chars: set.chars, source }));
        }
        context.node()?;
        let mut word_sets = set.word_sets();
        if !set.chars.is_empty() {
            word_sets.push(vec![set.chars.clone()]);
        }
        word_sets.sort_by(|one, other| other.len().cmp(&one.len()).then_with(|| compare_words(one, other)));
        let mut alternatives = Vec::new();
        for word in word_sets {
            context.node()?;
            let mut elements = Vec::new();
            for chars in word {
                context.node()?;
                elements.push(Element::Class { chars, source });
            }
            alternatives.push(Concat { elements, source });
        }
        Ok(Made::Node(Element::Alternation { alternatives, source }))
    }

    fn group(&mut self, id: Id, context: &Context) -> Result<Made, Fail> {
        context.node()?;
        let alternatives = self.alternatives(&self.pattern.node(id).children.clone(), context)?;
        if context.simplify {
            if alternatives.is_empty() {
                return Ok(Made::EmptySet);
            }
            if alternatives.len() == 1 && alternatives[0].elements.is_empty() {
                return Ok(Made::EmptyConcat);
            }
        }
        Ok(Made::Node(Element::Alternation { alternatives, source: self.span(id) }))
    }

    fn quantifier(&mut self, id: Id, context: &Context) -> Result<Made, Fail> {
        let node = self.pattern.node(id);
        let (min, max, lazy, inner) = (node.min, node.max, !node.greedy, node.children[0]);
        if context.simplify {
            if max == 0.0 {
                return Ok(Made::EmptyConcat);
            }
            if min == 1.0 && max == 1.0 {
                return self.element(inner, context);
            }
        }
        context.node()?;
        let alternatives = match self.pattern.node(inner).kind {
            Kind::CapturingGroup | Kind::Group => {
                self.alternatives(&self.pattern.node(inner).children.clone(), context)?
            }
            _ => match self.element(inner, context)? {
                Made::EmptySet => Vec::new(),
                made => {
                    context.node()?;
                    let elements = match made {
                        Made::Node(element) => vec![element],
                        _ => Vec::new(),
                    };
                    vec![Concat { elements, source: self.span(inner) }]
                }
            },
        };
        if context.simplify {
            if alternatives.is_empty() {
                return Ok(if min == 0.0 { Made::EmptyConcat } else { Made::EmptySet });
            }
            if alternatives.len() == 1 && alternatives[0].elements.is_empty() {
                return Ok(Made::EmptyConcat);
            }
        }
        Ok(Made::Node(Element::Quantifier { alternatives, min, max, lazy, source: self.span(id) }))
    }

    pub(super) fn unknown(&mut self, id: Id, context: &Context) -> Result<Made, Fail> {
        context.node()?;
        let raw = self.pattern.raw(id).ok_or(Fail::Refused)?;
        Ok(Made::Node(Element::Unknown { id: raw, source: self.span(id) }))
    }
}

/// `_createDisabledElement`.
pub(super) fn disabled(context: &Context, source: Span) -> Result<Made, Fail> {
    if context.simplify {
        return Ok(Made::EmptySet);
    }
    context.node()?;
    Ok(Made::Node(Element::Alternation { alternatives: Vec::new(), source }))
}


/// `CharSet#compare`.
pub fn compare_sets(one: &CharSet, other: &CharSet) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let key = |set: &CharSet| set.ranges.first().map(|range| range.0);
    one.max
        .cmp(&other.max)
        .then_with(|| match (key(one), key(other)) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(low), Some(other_low)) => low.cmp(&other_low),
        })
        .then_with(|| one.ranges.len().cmp(&other.ranges.len()))
        .then_with(|| one.ranges.cmp(&other.ranges))
}

fn compare_words(one: &[CharSet], other: &[CharSet]) -> std::cmp::Ordering {
    one.iter()
        .zip(other)
        .map(|(set, other_set)| compare_sets(set, other_set))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}
