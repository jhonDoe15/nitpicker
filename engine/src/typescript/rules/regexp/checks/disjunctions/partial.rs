//! The nested alternatives of an alternative and the plugin's `PartialParser`: the alternative parsed so that every
//! path goes through one nested alternative, everything off that path parsed as refa parses it.
use super::super::super::analysis::cache::Analysis;
use super::super::super::ast::{Id, Kind, Pattern};
use super::super::super::automata::Fail;
use super::super::super::automata::parser::{Assertions, Backreferences, Options, Parser};
use super::super::super::automata::tree::{Concat, Element, Expression};
use std::collections::HashSet;

/// `iterateNestedAlternatives`: the alternatives of groups with more than one, and the parts of plain classes with
/// more than one.
pub fn nested_alternatives(pattern: &Pattern, alternative: Id, out: &mut Vec<Id>) {
    for element in pattern.children(alternative) {
        let node = pattern.node(*element);
        if matches!(node.kind, Kind::Group | Kind::CapturingGroup) {
            for inner in &node.children {
                if node.children.len() > 1 {
                    out.push(*inner);
                }
                nested_alternatives(pattern, *inner, out);
            }
        }
        if node.kind == Kind::CharacterClass && !node.negate {
            let mut nested = Vec::new();
            for inner in &node.children {
                class_parts(pattern, *inner, &mut nested);
            }
            if nested.len() > 1 {
                out.extend(nested);
            }
        }
    }
}

fn class_parts(pattern: &Pattern, id: Id, nested: &mut Vec<Id>) {
    let node = pattern.node(id);
    match node.kind {
        Kind::CharacterClassRange => {
            let (min, max) = (node.children[0], node.children[1]);
            let (low, high) = (pattern.node(min).value, pattern.node(max).value);
            if low == high {
                nested.push(id);
            } else if low + 1 == high {
                nested.extend([min, max]);
            } else {
                nested.extend([id, min, max]);
            }
        }
        Kind::ClassStringDisjunction => nested.extend(node.children.iter().copied()),
        Kind::CharacterClass if !node.negate => {
            for inner in &node.children {
                class_parts(pattern, *inner, nested);
            }
        }
        _ => nested.push(id),
    }
}

pub struct PartialParser<'a, 'p, 'r> {
    pub parser: &'a mut Parser<'p>,
    pub analysis: &'a Analysis<'r>,
    pattern: &'r Pattern,
    nested: Id,
    ancestors: HashSet<Id>,
}

impl<'a, 'p, 'r> PartialParser<'a, 'p, 'r> {
    pub fn new(parser: &'a mut Parser<'p>, analysis: &'a Analysis<'r>, nested: Id) -> Self {
        let pattern = analysis.pattern;
        let mut ancestors: HashSet<Id> = pattern.ancestors(nested).collect();
        ancestors.insert(nested);
        PartialParser {
            parser,
            analysis,
            pattern,
            nested,
            ancestors,
        }
    }

    fn span(&self, id: Id) -> (u32, u32) {
        let node = self.pattern.node(id);
        (node.start, node.end)
    }

    /// `parse(alternative, nested)` of an alternative.
    pub fn parse(&mut self, alternative: Id) -> Result<Expression, Fail> {
        let concat = self.alternative(alternative)?;
        Ok(Expression {
            alternatives: vec![concat],
            source: self.span(alternative),
        })
    }

    fn alternative(&mut self, id: Id) -> Result<Concat, Fail> {
        let mut elements = Vec::new();
        for element in self.pattern.children(id).to_vec() {
            elements.push(self.element(element)?);
        }
        Ok(Concat {
            elements,
            source: self.span(id),
        })
    }

    fn alternatives(&mut self, ids: &[Id]) -> Result<Vec<Concat>, Fail> {
        if let Some(on_path) = ids.iter().find(|id| self.ancestors.contains(id)) {
            return Ok(vec![self.alternative(*on_path)?]);
        }
        let mut out = Vec::new();
        for id in ids {
            out.extend(self.parser.parse(*id, options())?.alternatives);
        }
        Ok(out)
    }

    fn string_alternatives(&mut self, ids: &[Id]) -> Result<Vec<Concat>, Fail> {
        if let Some(on_path) = ids.iter().find(|id| self.ancestors.contains(id)) {
            return Ok(vec![self.string_alternative(*on_path)?]);
        }
        ids.iter().map(|id| self.string_alternative(*id)).collect()
    }

    fn string_alternative(&mut self, id: Id) -> Result<Concat, Fail> {
        let mut elements = Vec::new();
        for element in self.pattern.children(id).to_vec() {
            elements.push(self.native(element)?);
        }
        Ok(Concat {
            elements,
            source: self.span(id),
        })
    }

    fn element(&mut self, id: Id) -> Result<Element, Fail> {
        if !self.ancestors.contains(&id) {
            return self.native(id);
        }
        let node = self.pattern.node(id);
        let source = self.span(id);
        match node.kind {
            Kind::CharacterClassRange if node.children.contains(&self.nested) => self.native(self.nested),
            Kind::CharacterClass => self.class(id),
            Kind::ClassStringDisjunction => Ok(Element::Alternation {
                alternatives: self.string_alternatives(&node.children.clone())?,
                source,
            }),
            Kind::Group | Kind::CapturingGroup => Ok(Element::Alternation {
                alternatives: self.alternatives(&node.children.clone())?,
                source,
            }),
            Kind::Quantifier => {
                let (min, max, lazy) = (node.min, node.max, !node.greedy);
                let inner = self.pattern.element(id);
                let alternatives = if matches!(self.pattern.node(inner).kind, Kind::Group | Kind::CapturingGroup) {
                    self.alternatives(&self.pattern.children(inner).to_vec())?
                } else {
                    vec![Concat {
                        elements: vec![self.element(inner)?],
                        source: self.span(inner),
                    }]
                };
                Ok(Element::Quantifier {
                    alternatives,
                    min,
                    max,
                    lazy,
                    source,
                })
            }
            _ => self.native(id),
        }
    }

    fn class(&mut self, id: Id) -> Result<Element, Fail> {
        let node = self.pattern.node(id);
        if node.negate || self.pattern.node(self.nested).kind == Kind::Alternative {
            return self.native(id);
        }
        match node.children.iter().find(|child| self.ancestors.contains(child)) {
            Some(child) => self.element(*child),
            None => self.native(id),
        }
    }

    /// `nativeParseElement`: as refa parses the element alone.
    fn native(&mut self, id: Id) -> Result<Element, Fail> {
        let node = self.pattern.node(id);
        let source = self.span(id);
        match node.kind {
            Kind::CharacterClassRange => {
                let (low, high) = (
                    self.pattern.node(node.children[0]).value,
                    self.pattern.node(node.children[1]).value,
                );
                Ok(Element::Class {
                    chars: self.analysis.created(vec![(low, high)]),
                    source,
                })
            }
            Kind::ClassStringDisjunction => {
                let alternatives: Result<Vec<Concat>, Fail> = node
                    .children
                    .clone()
                    .iter()
                    .map(|at| self.string_alternative(*at))
                    .collect();
                Ok(Element::Alternation {
                    alternatives: alternatives?,
                    source,
                })
            }
            _ => {
                let mut expression = self.parser.parse(id, options())?;
                if let [only] = expression.alternatives.as_mut_slice()
                    && only.elements.len() == 1
                {
                    return Ok(only.elements.remove(0));
                }
                Ok(Element::Alternation {
                    alternatives: expression.alternatives,
                    source,
                })
            }
        }
    }
}

fn options() -> Options {
    Options::new(Backreferences::Throw, Assertions::Throw)
}
