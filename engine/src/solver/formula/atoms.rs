//! The unknowns and literals of a question: each stable leaf is one unknown, wherever it is read.
use super::encode::Encoding;
use super::numbers::is_exact_number;
use super::vectors::{self, Vector, Width};
use super::{Arith, Bool, Refusal};
use crate::solver::numbers::Rational;
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::logic_terms::{Term, key};
use std::rc::Rc;

impl Encoding {
    fn atom_id(&self, sort: &str, node: &Term) -> String {
        let stable = node.kind != "opaque" && (self.options.same_calls || is_side_effect_free(node, false));
        if stable {
            format!("{sort}:{}", key(node))
        } else {
            format!("{sort}:occurrence {}", self.atoms.len())
        }
    }

    /// `vectorAtom`: the leaf's unknown, made in the first width it is read in; a leaf first read as a plain number
    /// is refused, as the JavaScript solver throws there.
    pub fn vector_atom(&mut self, node: &Term, width: Width) -> Result<Vector, Refusal> {
        let id = self.atom_id("value", node);
        if let Some(made) = self.vectors.get(&id).copied() {
            self.read_unsigned(made.0, width);
            return vectors::atom(self, made, width, false);
        }
        if self.atoms.contains_key(&id) {
            return Err(Refusal::MixedSorts);
        }
        let made = (self.fresh_whole(), width);
        self.atoms.insert(id.clone(), made.0);
        self.vectors.insert(id, made);
        self.read_unsigned(made.0, width);
        vectors::atom(self, made, width, true)
    }

    fn read_unsigned(&mut self, unknown: usize, width: Width) {
        if !width.signed {
            self.unsigned.insert(unknown);
        }
    }

    fn number(&mut self) -> usize {
        self.whole.push(self.options.integers);
        self.whole.len() - 1
    }

    pub(super) fn flag_atom(&mut self, sort: &str, node: &Term) -> Rc<Bool> {
        let id = self.atom_id(sort, node);
        let next = self.flags;
        let flag = *self.atoms.entry(id).or_insert(next);
        self.flags = self.flags.max(flag + 1);
        Rc::new(Bool::Flag(flag))
    }

    pub(super) fn number_atom(&mut self, node: &Term) -> Result<usize, Refusal> {
        let id = self.atom_id("value", node);
        if self.vectors.contains_key(&id) {
            return Err(Refusal::MixedSorts);
        }
        if let Some(found) = self.atoms.get(&id) {
            return Ok(*found);
        }
        let made = self.number();
        self.atoms.insert(id, made);
        Ok(made)
    }

    pub(super) fn literal_value(&mut self, node: &Term) -> Result<Rc<Arith>, Refusal> {
        let text = node.value().unwrap_or("undefined");
        if let Some((_, found)) = self.literals.iter().find(|(known, _)| known == text) {
            return Ok(found.clone());
        }
        let exact = Rational::of_decimal(text).filter(|_| is_exact_number(node));
        let same = |known: &Arith| matches!((known, &exact), (Arith::Constant(known), Some(exact)) if known == exact);
        if let Some((_, found)) = self.literals.iter().find(|(_, known)| same(known)) {
            return Ok(found.clone());
        }
        let made = match exact {
            Some(exact) if self.options.integers && !exact.is_integer() => {
                return Err(Refusal::FractionAmongWholeNumbers);
            }
            Some(exact) => Rc::new(Arith::Constant(exact)),
            None => Rc::new(Arith::Unknown(self.number())),
        };
        self.literals.push((text.to_string(), made.clone()));
        Ok(made)
    }
}
