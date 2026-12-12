//! The search for an assignment of the facts that makes every formula true and that the numbers can meet.
use super::formula::lower::{Atom, Nnf};
use super::numbers::Rational;
use super::theory::{feasible, never_zero, relaxed, Constraint, Found, Linear, Outcome, Problem, Relation};
use super::Budget;
use std::rc::Rc;

pub struct Search<'a> {
    pub atoms: &'a [Atom],
    pub whole: &'a [bool],
    pub roots: Rc<Vec<Nnf>>,
    pub assigned: Vec<Option<bool>>,
    pub trail: Vec<usize>,
    pub budget: &'a mut Budget,
    pub model: Option<Vec<Rational>>,
}

impl Search<'_> {
    fn value(&self, formula: &Nnf) -> Option<bool> {
        match formula {
            Nnf::Constant(value) => Some(*value),
            Nnf::Fact(atom, holds) => self.assigned[*atom].map(|assigned| assigned == *holds),
            Nnf::All(parts) => {
                let mut open = false;
                for part in parts {
                    match self.value(part) {
                        Some(false) => return Some(false),
                        None => open = true,
                        Some(true) => {}
                    }
                }
                if open { None } else { Some(true) }
            }
            Nnf::Any(parts) => {
                let mut open = false;
                for part in parts {
                    match self.value(part) {
                        Some(true) => return Some(true),
                        None => open = true,
                        Some(false) => {}
                    }
                }
                if open { None } else { Some(false) }
            }
        }
    }

    fn undecided(&self, formula: &Nnf) -> Option<(usize, bool)> {
        match formula {
            Nnf::Constant(_) => None,
            Nnf::Fact(atom, holds) => self.assigned[*atom].is_none().then_some((*atom, *holds)),
            Nnf::All(parts) | Nnf::Any(parts) => parts.iter().filter(|part| self.value(part).is_none()).find_map(|part| self.undecided(part)),
        }
    }

    /// The facts an undecided formula leaves no choice about.
    fn forced(&self, formula: &Nnf, found: &mut Vec<(usize, bool)>) {
        match formula {
            Nnf::Constant(_) => {}
            Nnf::Fact(atom, holds) => found.push((*atom, *holds)),
            Nnf::All(parts) => parts.iter().filter(|part| self.value(part).is_none()).for_each(|part| self.forced(part, found)),
            Nnf::Any(parts) => {
                let mut open = parts.iter().filter(|part| self.value(part) != Some(false));
                if let (Some(only), None) = (open.next(), open.next()) {
                    self.forced(only, found);
                }
            }
        }
    }

    pub fn numbers(&self) -> (Vec<Constraint>, Vec<Linear>) {
        let mut constraints = Vec::new();
        let mut apart = Vec::new();
        for (atom, assigned) in self.atoms.iter().zip(&self.assigned) {
            let (Atom::Related(constraint), Some(holds)) = (atom, assigned) else { continue };
            match (constraint.relation, holds) {
                (_, true) => constraints.push(constraint.clone()),
                (Relation::AtMost, false) => constraints.push(Constraint { form: constraint.form.negated(), relation: Relation::Below }),
                (Relation::Below, false) => constraints.push(Constraint { form: constraint.form.negated(), relation: Relation::AtMost }),
                (Relation::Equal, false) => apart.push(constraint.form.clone()),
            }
        }
        apart.retain(|form| !never_zero(form, self.whole));
        (constraints, apart)
    }

    fn settled(&mut self) -> Outcome {
        let (constraints, apart) = self.numbers();
        let found = feasible(&Problem { whole: self.whole, constraints, apart }, self.budget);
        let outcome = found.outcome();
        if let Found::Model(model) = found {
            self.model = Some(model);
        }
        outcome
    }

    fn assign(&mut self, atom: usize, holds: bool) {
        self.assigned[atom] = Some(holds);
        self.trail.push(atom);
    }

    /// Assigns what the formulas force until nothing more follows; false when they contradict each other.
    fn propagated(&mut self, numeric: &mut bool) -> bool {
        let roots = self.roots.clone();
        loop {
            let mut found = Vec::new();
            for root in roots.iter() {
                match self.value(root) {
                    Some(false) => return false,
                    None => self.forced(root, &mut found),
                    Some(true) => {}
                }
            }
            let mut changed = false;
            for (atom, holds) in found {
                match self.assigned[atom] {
                    None => {
                        self.assign(atom, holds);
                        *numeric |= matches!(self.atoms[atom], Atom::Related(_));
                        changed = true;
                    }
                    Some(known) if known != holds => return false,
                    Some(_) => {}
                }
            }
            if !changed {
                return true;
            }
        }
    }

    fn explored(&mut self, mut numeric: bool) -> Outcome {
        if !self.propagated(&mut numeric) {
            return Outcome::Unsatisfiable;
        }
        if numeric {
            let (constraints, apart) = self.numbers();
            if relaxed(&Problem { whole: self.whole, constraints, apart }, self.budget) == Outcome::Unsatisfiable {
                return Outcome::Unsatisfiable;
            }
        }
        let roots = self.roots.clone();
        let Some((atom, preferred)) = roots.iter().filter(|root| self.value(root).is_none()).find_map(|root| self.undecided(root)) else {
            return self.settled();
        };
        match self.branch(atom, preferred) {
            Outcome::Satisfiable => Outcome::Satisfiable,
            first => match (first, self.branch(atom, !preferred)) {
                (_, Outcome::Satisfiable) => Outcome::Satisfiable,
                (Outcome::Unsatisfiable, Outcome::Unsatisfiable) => Outcome::Unsatisfiable,
                _ => Outcome::Unknown,
            },
        }
    }

    fn branch(&mut self, atom: usize, holds: bool) -> Outcome {
        if !self.budget.spend() {
            return Outcome::Unknown;
        }
        let mark = self.trail.len();
        self.assign(atom, holds);
        let outcome = self.explored(matches!(self.atoms[atom], Atom::Related(_)));
        if outcome != Outcome::Satisfiable {
            for undone in self.trail.split_off(mark) {
                self.assigned[undone] = None;
            }
        }
        outcome
    }

    pub fn run(&mut self) -> Outcome {
        self.explored(true)
    }
}
