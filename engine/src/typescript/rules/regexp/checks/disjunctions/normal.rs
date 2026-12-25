//! The normalized nodes `isCoveredNode` compares: characters as sets, quantifiers as their required copies and an
//! optional rest, groups and lookarounds as their alternatives, each made once and only when asked for.
use super::super::super::analysis::chars::CharSet;
use super::super::super::ast::{Id, Kind, Look};
use super::super::super::automata::Fail;
use super::covered::Covered;
use std::rc::Rc;

const MAX_COPIES: f64 = 100_000.0;

pub enum Norm {
    Other(Id),
    Char(CharSet),
    Alt(Rc<Vec<Rc<Norm>>>),
    Node(Id),
    Words(Rc<Vec<Rc<Norm>>>),
    Look(Id),
    Optional(Id, f64),
}

impl Covered<'_, '_> {
    fn flattened(items: impl IntoIterator<Item = Rc<Norm>>) -> Vec<Rc<Norm>> {
        let mut out = Vec::new();
        for item in items {
            match &*item {
                Norm::Alt(elements) => out.extend(elements.iter().cloned()),
                _ => out.push(item),
            }
        }
        out
    }

    fn single_or_alt(elements: Vec<Rc<Norm>>) -> Rc<Norm> {
        if elements.len() == 1 {
            return elements[0].clone();
        }
        Rc::new(Norm::Alt(Rc::new(elements)))
    }

    pub(super) fn normalize(&mut self, id: Id) -> Result<Rc<Norm>, Fail> {
        if let Some(known) = self.normal.get(&id) {
            return Ok(known.clone());
        }
        let normal = self.normalize_uncached(id)?;
        self.normal.insert(id, normal.clone());
        Ok(normal)
    }

    fn normalize_uncached(&mut self, id: Id) -> Result<Rc<Norm>, Fail> {
        let pattern = self.analysis.pattern;
        let node = pattern.node(id);
        Ok(match node.kind {
            Kind::Alternative => {
                let mut elements = Vec::new();
                for child in node.children.clone() {
                    elements.push(self.normalize(child)?);
                }
                Self::single_or_alt(Self::flattened(elements))
            }
            Kind::Quantifier => self.quantifier(id)?,
            Kind::CapturingGroup | Kind::Group | Kind::Pattern => match node.children.as_slice() {
                [only] => self.normalize(*only)?,
                _ => Rc::new(Norm::Node(id)),
            },
            Kind::Assertion(Look::Lookahead | Look::Lookbehind) => Rc::new(Norm::Look(id)),
            Kind::Assertion(_) | Kind::Backreference => Rc::new(Norm::Other(id)),
            _ => {
                let set = self.analysis.set(id);
                if set.words.is_empty() {
                    Rc::new(Norm::Char(set.chars.clone()))
                } else {
                    let mut sets = set.word_sets();
                    if !set.chars.is_empty() {
                        sets.push(vec![set.chars.clone()]);
                    }
                    let alternatives = sets.into_iter().map(|word| {
                        Rc::new(Norm::Alt(Rc::new(
                            word.into_iter().map(|chars| Rc::new(Norm::Char(chars))).collect(),
                        )))
                    });
                    Rc::new(Norm::Words(Rc::new(alternatives.collect())))
                }
            }
        })
    }

    /// `NormalizedOptional.fromQuantifier`.
    fn quantifier(&mut self, id: Id) -> Result<Rc<Norm>, Fail> {
        let node = self.analysis.pattern.node(id);
        let (min, max) = (node.min, node.max);
        if min > MAX_COPIES {
            return Err(Fail::Refused);
        }
        let required = if min > 0.0 {
            let element = self.normalize(self.analysis.pattern.element(id))?;
            let copies = std::iter::repeat_n(element, min as usize);
            Some(Self::single_or_alt(Self::flattened(copies)))
        } else {
            None
        };
        let rest = max - min;
        if rest > 0.0 {
            let optional = Rc::new(Norm::Optional(id, rest));
            return Ok(match required {
                Some(required) => Rc::new(Norm::Alt(Rc::new(Self::flattened([required, optional])))),
                None => optional,
            });
        }
        Ok(required.unwrap_or_else(|| Rc::new(Norm::Other(id))))
    }

    /// The alternatives of a group, pattern or lookaround, each as an alternative.
    pub(super) fn alternatives_of(&mut self, id: Id) -> Result<Rc<Vec<Rc<Norm>>>, Fail> {
        if let Some(known) = self.alternatives.get(&id) {
            return Ok(known.clone());
        }
        let mut out = Vec::new();
        for child in self.analysis.pattern.children(id).to_vec() {
            let normal = self.normalize(child)?;
            out.push(match &*normal {
                Norm::Alt(_) => normal,
                _ => Rc::new(Norm::Alt(Rc::new(vec![normal]))),
            });
        }
        let out = Rc::new(out);
        self.alternatives.insert(id, out.clone());
        Ok(out)
    }

    pub(super) fn disjunction(&mut self, normal: &Norm) -> Result<Option<Rc<Vec<Rc<Norm>>>>, Fail> {
        Ok(match normal {
            Norm::Node(id) => Some(self.alternatives_of(*id)?),
            Norm::Words(alternatives) => Some(alternatives.clone()),
            _ => None,
        })
    }

    pub(super) fn element(&mut self, optional: Id) -> Result<Rc<Norm>, Fail> {
        self.normalize(self.analysis.pattern.element(optional))
    }
}
