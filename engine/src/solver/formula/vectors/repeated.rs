//! An operation on the same operands gives the same result: the result is kept and used again, and two operations of
//! one kind on operands that may turn out equal get the fact that their results are equal then.
use super::{Vector, Width, compared};
use crate::solver::formula::{Arith, Bool, Compare};
use crate::typescript::rules::logic_terms::Term;
use std::rc::Rc;

/// The operations whose result the sums alone do not follow from operands known to be equal.
const FOLLOWED: [&str; 9] = ["*", "/", "%", "<<", ">>", ">>>", "&", "|", "^"];
const EITHER_WAY: [&str; 5] = ["+", "*", "&", "|", "^"];

#[derive(Debug)]
pub struct Operation {
    kind: &'static str,
    operator: Option<String>,
    width: Width,
    operands: Vec<Vector>,
    result: Vector,
}

fn is_same(left: &Vector, right: &Vector) -> bool {
    left.width == right.width
        && match (left.value.as_ref(), right.value.as_ref()) {
            (Arith::Constant(one), Arith::Constant(other)) => one == other,
            (Arith::Unknown(one), Arith::Unknown(other)) => one == other,
            _ => Rc::ptr_eq(&left.value, &right.value),
        }
}

fn equal(left: &Vector, right: &Vector) -> Rc<Bool> {
    compared(Compare::Equal, &left.value, &right.value)
}

impl Operation {
    pub fn new(node: &Term, width: Width, operands: &[&Vector], result: &Vector) -> Operation {
        let operands = operands.iter().copied().cloned().collect();
        Operation {
            kind: node.kind,
            operator: node.value().map(str::to_string),
            width,
            operands,
            result: result.clone(),
        }
    }

    fn is_either_way(&self) -> bool {
        self.kind == "binary"
            && self
                .operator
                .as_deref()
                .is_some_and(|operator| EITHER_WAY.contains(&operator))
    }

    /// The result, when the node does this very operation.
    pub fn result_for(&self, node: &Term, width: Width, operands: &[&Vector]) -> Option<Vector> {
        if self.kind != node.kind
            || self.operator.as_deref() != node.value()
            || self.width != width
            || self.operands.len() != operands.len()
        {
            return None;
        }
        let in_order = self
            .operands
            .iter()
            .zip(operands)
            .all(|(own, other)| is_same(own, other));
        let turned = || {
            self.is_either_way()
                && self
                    .operands
                    .iter()
                    .rev()
                    .zip(operands)
                    .all(|(own, other)| is_same(own, other))
        };
        (in_order || turned()).then(|| self.result.clone())
    }

    fn is_followed(&self) -> bool {
        self.kind == "binary"
            && self
                .operator
                .as_deref()
                .is_some_and(|operator| FOLLOWED.contains(&operator))
            && !matches!(self.result.value.as_ref(), Arith::Constant(_))
    }

    fn is_alike(&self, other: &Operation) -> bool {
        let widths = |operation: &Operation| {
            operation
                .operands
                .iter()
                .map(|operand| operand.width)
                .collect::<Vec<Width>>()
        };
        self.operator == other.operator && self.width == other.width && widths(self) == widths(other)
    }

    /// "Some operand differs, or the results are equal"; nothing when two operands are different numbers.
    fn agrees_with<'a>(&self, operands: impl Iterator<Item = &'a Vector>, result: &Vector) -> Option<Rc<Bool>> {
        let mut parts = Vec::new();
        for (own, other) in self
            .operands
            .iter()
            .zip(operands)
            .filter(|(own, other)| !is_same(own, other))
        {
            if own.least > other.most || other.least > own.most {
                return None;
            }
            parts.push(Rc::new(Bool::Not(equal(own, other))));
        }
        parts.push(equal(&self.result, result));
        Some(Rc::new(Bool::Any(parts)))
    }
}

/// How many pairs of operations there are to compare.
pub fn pairs_of(operations: &[Operation]) -> usize {
    operations.len().saturating_mul(operations.len()) / 2
}

/// For every two operations of one kind: equal operands give equal results.
pub fn agreements(operations: &[Operation]) -> Vec<Rc<Bool>> {
    let followed: Vec<&Operation> = operations.iter().filter(|operation| operation.is_followed()).collect();
    let mut facts = Vec::new();
    for (index, one) in followed.iter().enumerate() {
        for other in followed[index + 1..].iter().filter(|other| one.is_alike(other)) {
            facts.extend(one.agrees_with(other.operands.iter(), &other.result));
            if one.is_either_way() {
                facts.extend(one.agrees_with(other.operands.iter().rev(), &other.result));
            }
        }
    }
    facts
}
