use crate::solver::formula::encode::Encoding;
use crate::solver::formula::lower::{Atom, Lowering, Nnf};
use crate::solver::formula::{Arith, Bool};
use crate::solver::{WORK_LIMIT, Work};
use std::collections::HashSet;
use std::rc::Rc;

pub struct Read {
    pub numbers: HashSet<usize>,
    pub flags: HashSet<usize>,
}

fn unknowns_in(arith: &Arith, found: &mut HashSet<usize>) {
    match arith {
        Arith::Constant(_) => {}
        Arith::Unknown(unknown) => {
            found.insert(*unknown);
        }
        Arith::Negated(operand) => unknowns_in(operand, found),
        Arith::Sum(left, right)
        | Arith::Difference(left, right)
        | Arith::Product(left, right)
        | Arith::Choice(_, left, right) => {
            unknowns_in(left, found);
            unknowns_in(right, found);
        }
    }
}

fn factors(lowering: &Lowering, unknown: usize, read: &mut Read) {
    match lowering
        .definitions
        .iter()
        .find(|definition| definition.product == unknown)
    {
        Some(definition) => [definition.left, definition.right]
            .into_iter()
            .for_each(|factor| factors(lowering, factor, read)),
        None => {
            read.numbers.insert(unknown);
        }
    }
}

fn collect(lowering: &Lowering, formula: &Nnf, read: &mut Read) {
    match formula {
        Nnf::Constant(_) => {}
        Nnf::Fact(atom, _) => match &lowering.atoms[*atom] {
            Atom::Flag(flag) => {
                read.flags.insert(*flag);
            }
            Atom::Related(constraint) => constraint
                .form
                .terms
                .keys()
                .for_each(|unknown| factors(lowering, *unknown, read)),
        },
        Nnf::All(parts) | Nnf::Any(parts) => parts.iter().for_each(|part| collect(lowering, part, read)),
    }
}

fn whole_reads(encoding: &Encoding) -> impl Iterator<Item = usize> + '_ {
    let integral = |(id, index): (&String, &usize)| {
        let number = id.starts_with("value:") && !encoding.vectors.contains_key(id);
        (number && encoding.whole.get(*index) == Some(&true)).then_some(*index)
    };
    encoding
        .atoms
        .iter()
        .filter(|_| !encoding.options.integers)
        .filter_map(integral)
}

fn lowered_into(lowering: &mut Lowering, formula: &Rc<Bool>, holds: bool, read: &mut Read) {
    if let Ok(lowered) = lowering.lowered(formula, holds) {
        collect(lowering, &lowered, read);
    }
}

/// What the question reads, or nothing when it is too long to look through.
pub fn read_by(encoding: &Encoding, facts: &[Rc<Bool>], asked: &Rc<Bool>) -> Option<Read> {
    let work = Work::new(WORK_LIMIT);
    let defining: HashSet<*const Bool> = encoding
        .defining
        .iter()
        .flat_map(|(_, range, _)| encoding.facts[range.clone()].iter().map(Rc::as_ptr))
        .collect();
    let mut read = Read {
        numbers: whole_reads(encoding).collect(),
        flags: HashSet::new(),
    };
    let mut lowering = Lowering::new(&encoding.whole, &work);
    for fact in facts.iter().filter(|fact| !defining.contains(&Rc::as_ptr(fact))) {
        lowered_into(&mut lowering, fact, true, &mut read);
    }
    lowered_into(&mut lowering, asked, false, &mut read);
    let mut waiting: Vec<(HashSet<usize>, &[Rc<Bool>])> = encoding
        .defining
        .iter()
        .map(|(value, range, made)| {
            let mut unknowns: HashSet<usize> = made.clone().collect();
            unknowns_in(value, &mut unknowns);
            (unknowns, &encoding.facts[range.clone()])
        })
        .collect();
    while let Some(index) = waiting
        .iter()
        .position(|(unknowns, _)| unknowns.iter().any(|unknown| read.numbers.contains(unknown)))
    {
        let (_, defined) = waiting.swap_remove(index);
        defined
            .iter()
            .for_each(|fact| lowered_into(&mut lowering, fact, true, &mut read));
    }
    (!work.is_spent()).then_some(read)
}
