//! `shared/logic/decide.mts`: every node of a term gets a number, a not-a-number flag and a truth value.
use super::constants::{folded, is_finite_constant};
use super::numbers::{bounds_of, is_arithmetic_operator, is_exact_number, is_integral};
use super::vectors::{self, Derived, Vector, Width};
use super::{Arith, Bool, Compare, Refusal};
use crate::solver::numbers::Rational;
use crate::solver::Options;
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::logic_terms::{key, Term};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

#[derive(Clone)]
struct Encoded {
    literal: Option<Term>,
    integral: bool,
    is_number: bool,
    value: Rc<Arith>,
    not_a_number: Rc<Bool>,
    truth: Rc<Bool>,
    vector: Option<Vector>,
}

pub struct Encoding {
    pub options: Options,
    pub atoms: HashMap<String, usize>,
    literals: Vec<(String, Rc<Arith>)>,
    pub vectors: HashMap<String, (usize, Width)>,
    pub unsigned: HashSet<usize>,
    pub defining: Vec<(Rc<Arith>, Range<usize>, Range<usize>)>,
    pub bits_of: HashMap<usize, Vec<usize>>,
    pub wraps: HashMap<(usize, Width), Vector>,
    pub derived: Vec<Derived>,
    /// The facts that already follow from how `derived` works its unknowns out.
    pub following: Vec<Range<usize>>,
    pub whole: Vec<bool>,
    pub flags: usize,
    pub facts: Vec<Rc<Bool>>,
}

fn constant(value: bool) -> Rc<Bool> {
    Rc::new(Bool::Constant(value))
}

fn not(operand: &Rc<Bool>) -> Rc<Bool> {
    Rc::new(Bool::Not(operand.clone()))
}

fn whole_number(value: i64) -> Rc<Arith> {
    Rc::new(Arith::Constant(Rational::whole(value)))
}

fn compared(compare: Compare, left: &Rc<Arith>, right: &Rc<Arith>) -> Rc<Bool> {
    Rc::new(Bool::Compared(compare, left.clone(), right.clone()))
}

impl Encoding {
    pub fn new(options: Options) -> Encoding {
        let (atoms, vectors, bits_of, wraps) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
        let unsigned = HashSet::new();
        let (literals, derived, whole, facts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (defining, following, flags) = (Vec::new(), Vec::new(), 0);
        Encoding { options, atoms, literals, vectors, unsigned, defining, bits_of, wraps, derived, following, whole, flags, facts }
    }

    fn atom_id(&self, sort: &str, node: &Term) -> String {
        let stable = node.kind != "opaque" && (self.options.same_calls || is_side_effect_free(node, false));
        if stable { format!("{sort}:{}", key(node)) } else { format!("{sort}:occurrence {}", self.atoms.len()) }
    }

    pub fn fresh_whole(&mut self) -> usize {
        self.whole.push(true);
        self.whole.len() - 1
    }

    /// Marks every fact since `mark` as one that follows from how its unknown is worked out.
    pub fn follows_from(&mut self, mark: usize) {
        self.following.push(mark..self.facts.len());
    }

    pub fn literal_unknowns(&self) -> impl Iterator<Item = usize> + '_ {
        self.literals.iter().filter_map(|(_, value)| match **value {
            Arith::Unknown(unknown) => Some(unknown),
            _ => None,
        })
    }

    pub fn has_vectors(&self) -> bool {
        !self.vectors.is_empty()
    }

    pub fn non_zero_divisors(&self) -> bool {
        self.options.non_zero_divisors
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

    fn flag_atom(&mut self, sort: &str, node: &Term) -> Rc<Bool> {
        let id = self.atom_id(sort, node);
        let next = self.flags;
        let flag = *self.atoms.entry(id).or_insert(next);
        self.flags = self.flags.max(flag + 1);
        Rc::new(Bool::Flag(flag))
    }

    fn number_atom(&mut self, node: &Term) -> Result<usize, Refusal> {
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

    fn literal_value(&mut self, node: &Term) -> Result<Rc<Arith>, Refusal> {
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
            Some(exact) if self.options.integers && !exact.is_integer() => return Err(Refusal::FractionAmongWholeNumbers),
            Some(exact) => Rc::new(Arith::Constant(exact)),
            None => Rc::new(Arith::Unknown(self.number())),
        };
        self.literals.push((text.to_string(), made.clone()));
        Ok(made)
    }

    fn value_of(&mut self, node: &Term, children: &[Encoded], integral: bool) -> Result<Rc<Arith>, Refusal> {
        if node.kind == "literal" {
            return self.literal_value(node);
        }
        let child = |index: usize| children.get(index).ok_or(Refusal::MissingOperand);
        if integral && is_arithmetic_operator(node) {
            let left = child(0)?.value.clone();
            if node.kind == "unary" {
                return Ok(Rc::new(Arith::Negated(left)));
            }
            let right = child(1)?.value.clone();
            return Ok(Rc::new(match node.value() {
                Some("+") => Arith::Sum(left, right),
                Some("-") => Arith::Difference(left, right),
                _ => Arith::Product(left, right),
            }));
        }
        if integral && node.kind == "conditional" {
            return Ok(Rc::new(Arith::Choice(child(0)?.truth.clone(), child(1)?.value.clone(), child(2)?.value.clone())));
        }
        let atom = self.number_atom(node)?;
        if integral {
            self.whole[atom] = true;
        }
        Ok(Rc::new(Arith::Unknown(atom)))
    }

    fn not_a_number(&mut self, node: &Term, operands: &[&Term], integral: bool) -> Rc<Bool> {
        let never = node.kind == "literal" || integral || is_finite_constant(node, operands) || self.options.integers || bounds_of(node).is_some_and(|bounds| bounds.number);
        if never { constant(false) } else { self.flag_atom("not-a-number", node) }
    }

    fn numeric(children: &[Encoded], relation: Rc<Bool>) -> Rc<Bool> {
        Rc::new(Bool::All(vec![not(&children[0].not_a_number), not(&children[1].not_a_number), relation]))
    }

    fn relation(&mut self, node: &Term, children: &[Encoded]) -> Result<Option<Rc<Bool>>, Refusal> {
        let strict_equality = node.kind == "binary" && matches!(node.value(), Some("===" | "!=="));
        if !node.is_comparison() && !strict_equality {
            return Ok(None);
        }
        let [left, right, ..] = children else { return Err(Refusal::MissingOperand) };
        if let (Some(first), Some(second)) = (&left.vector, &right.vector) {
            if node.is_comparison() {
                return vectors::related(self, node.value(), first, second).map(Some);
            }
            let equal = vectors::equal(self, first, second);
            return Ok(Some(if node.value() == Some("===") { equal } else { not(&equal) }));
        }
        if strict_equality {
            let equal = Encoding::numeric(children, compared(Compare::Equal, &left.value, &right.value));
            return Ok(Some(if node.value() == Some("===") { equal } else { not(&equal) }));
        }
        if !(left.is_number && right.is_number) {
            return Ok(Some(self.flag_atom("truth", node)));
        }
        let related = match node.value() {
            Some("<") => compared(Compare::Below, &left.value, &right.value),
            Some("<=") => compared(Compare::AtMost, &left.value, &right.value),
            Some(">") => compared(Compare::Below, &right.value, &left.value),
            _ => compared(Compare::AtMost, &right.value, &left.value),
        };
        Ok(Some(Encoding::numeric(children, related)))
    }

    fn connective(node: &Term, children: &[Encoded]) -> Result<Option<Rc<Bool>>, Refusal> {
        let child = |index: usize| children.get(index).map(|child| child.truth.clone()).ok_or(Refusal::MissingOperand);
        if node.is_not() {
            return Ok(Some(Rc::new(Bool::Not(child(0)?))));
        }
        if node.is_logical("&&") {
            return Ok(Some(Rc::new(Bool::All(vec![child(0)?, child(1)?]))));
        }
        if node.is_logical("||") {
            return Ok(Some(Rc::new(Bool::Any(vec![child(0)?, child(1)?]))));
        }
        if node.kind == "conditional" {
            return Ok(Some(Rc::new(Bool::Choice(child(0)?, child(1)?, child(2)?))));
        }
        Ok(None)
    }

    fn truth_of(&mut self, node: &Term, children: &[Encoded]) -> Result<Rc<Bool>, Refusal> {
        if node.is_boolean_literal() {
            return Ok(constant(node.value() == Some("true")));
        }
        if let Some(joined) = Encoding::connective(node, children)? {
            return Ok(joined);
        }
        if let Some(related) = self.relation(node, children)? {
            return Ok(related);
        }
        Ok(self.flag_atom("truth", node))
    }

    fn assume_model(&mut self, node: &Term, value: &Rc<Arith>, not_a_number: &Rc<Bool>, vector: Option<&Vector>) {
        let Some(bounds) = bounds_of(node) else { return };
        if let Some(vector) = vector {
            vectors::bounded(self, vector, bounds.least, bounds.below, bounds.never_negative);
            return;
        }
        if let Some(least) = bounds.least {
            self.facts.push(compared(Compare::AtMost, &whole_number(least), value));
        }
        if let Some(below) = bounds.below {
            self.facts.push(compared(Compare::Below, value, &whole_number(below)));
        }
        if bounds.never_negative {
            self.facts.push(Rc::new(Bool::Any(vec![not_a_number.clone(), compared(Compare::AtMost, &whole_number(0), value)])));
        }
    }

    fn encoded(&mut self, node: &Term) -> Result<Encoded, Refusal> {
        let children = node.children.iter().map(|child| self.encoded(child)).collect::<Result<Vec<Encoded>, Refusal>>()?;
        let read: Vec<&Term> = node.children.iter().zip(&children).map(|(child, encoded)| encoded.literal.as_ref().unwrap_or(child)).collect();
        let literal = folded(node, &read);
        let node = literal.as_ref().unwrap_or(node);
        let wholes: Vec<bool> = children.iter().map(|child| child.integral).collect();
        let integral = is_integral(node, &wholes);
        let operands: Vec<Option<Vector>> = children.iter().map(|child| child.vector.clone()).collect();
        let (mark, made_from) = (self.facts.len(), self.whole.len());
        let vector = vectors::vector_of(self, node, &operands, children.first().map(|child| &child.truth))?;
        if let Some(made) = vector.as_ref().filter(|_| self.facts.len() > mark) {
            self.defining.push((made.value.clone(), mark..self.facts.len(), made_from..self.whole.len()));
        }
        let (value, not_a_number) = match &vector {
            Some(vector) => (vector.value.clone(), constant(false)),
            None => (self.value_of(node, &children, integral)?, self.not_a_number(node, &read, integral)),
        };
        self.assume_model(node, &value, &not_a_number, vector.as_ref());
        let truth = self.truth_of(node, &children)?;
        let is_number = node.kind != "literal" || is_exact_number(node);
        Ok(Encoded { literal, integral, is_number, value, not_a_number, truth, vector })
    }

    pub fn truth(&mut self, root: &Term) -> Result<Rc<Bool>, Refusal> {
        Ok(self.encoded(root)?.truth)
    }

    /// `Distinct` over every literal: two literals with different text never have the same value.
    pub fn distinct_literals(&self) -> Vec<Rc<Bool>> {
        let mut facts = Vec::new();
        for (index, (_, first)) in self.literals.iter().enumerate() {
            for (_, second) in &self.literals[index + 1..] {
                facts.push(not(&compared(Compare::Equal, first, second)));
            }
        }
        facts
    }
}
