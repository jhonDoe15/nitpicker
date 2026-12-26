//! Functions on numbers.
use super::super::super::value::{Item, Seq};
use super::{Call, half_up};
use std::cmp::Ordering;

impl Call<'_, '_, '_> {
    pub fn on_numbers(&self) -> Option<Seq> {
        Some(match self.key() {
            ("max", 1) => self.extreme(Ordering::Greater),
            ("min", 1) => self.extreme(Ordering::Less),
            ("sum", 1 | 2) => self.sum(),
            ("avg", 1) => {
                let atoms = self.atoms(0);
                if atoms.is_empty() {
                    return Some(Seq::Empty);
                }
                Seq::One(Item::Real(self.total(&atoms) / atoms.len() as f64))
            }
            ("abs", 1) => match self.atom(0) {
                Some(Item::Whole(whole)) => Seq::whole(whole.abs()),
                _ => self.rounded(f64::abs),
            },
            ("floor", 1) => self.rounded(f64::floor),
            ("ceiling", 1) => self.rounded(f64::ceil),
            ("round", 1) => self.rounded(half_up),
            _ => return None,
        })
    }

    /// The first of the values that no other one is `better` than.
    fn extreme(&self, better: Ordering) -> Seq {
        let best = self.atoms(0).into_iter().reduce(|current, atom| {
            if self.machine.compare(&atom, &current) == Some(better) {
                atom
            } else {
                current
            }
        });
        best.map_or(Seq::Empty, Seq::One)
    }

    fn sum(&self) -> Seq {
        let atoms = self.atoms(0);
        if atoms.is_empty() {
            return self.arguments.get(1).cloned().unwrap_or(Seq::whole(0));
        }
        let whole = |atom: &Item| match atom {
            Item::Whole(whole) => Some(*whole),
            _ => None,
        };
        match atoms.iter().map(whole).sum::<Option<i64>>() {
            Some(sum) => Seq::whole(sum),
            None => Seq::One(Item::Real(self.total(&atoms))),
        }
    }

    fn total(&self, atoms: &[Item]) -> f64 {
        atoms.iter().map(|atom| self.machine.number_of(atom)).sum()
    }

    fn rounded(&self, round: fn(f64) -> f64) -> Seq {
        match self.atom(0) {
            Some(Item::Whole(whole)) => Seq::whole(whole),
            Some(other) => Seq::One(Item::Real(round(self.machine.number_of(&other)))),
            None => Seq::Empty,
        }
    }
}
