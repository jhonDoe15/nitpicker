//! Functions on sequences and on truth values.
use super::super::super::value::{Item, Seq};
use super::Call;

impl Call<'_, '_, '_> {
    pub fn on_sequences(&self) -> Option<Seq> {
        Some(match self.key() {
            ("true", 0) => Seq::flag(true),
            ("false", 0) => Seq::flag(false),
            ("not", 1) => Seq::flag(!self.machine.truth(&self.arguments[0])),
            ("boolean", 1) => Seq::flag(self.machine.truth(&self.arguments[0])),
            ("exists", 1) => Seq::flag(!self.arguments[0].is_empty()),
            ("empty", 1) => Seq::flag(self.arguments[0].is_empty()),
            ("count", 1) => Seq::whole(self.arguments[0].len() as i64),
            ("data", 1) => Seq::from(self.atoms(0)),
            ("distinct-values", 1) => {
                let mut kept: Vec<Item> = Vec::new();
                for atom in self.atoms(0) {
                    if !kept.iter().any(|known| self.machine.same(known, &atom)) {
                        kept.push(atom);
                    }
                }
                Seq::from(kept)
            }
            ("sort", 1) => self.sorted(),
            ("reverse", 1) => {
                let mut all = self.arguments[0].clone().into_vec();
                all.reverse();
                Seq::from(all)
            }
            ("head", 1) => self.first(0).map_or(Seq::Empty, |first| Seq::One(first.clone())),
            ("tail", 1) => self.kept(|at| at > 0),
            ("subsequence", 2 | 3) => self.kept(self.window()),
            ("remove", 2) => {
                let removed = self.number(1, 0) as usize;
                self.kept(|at| at + 1 != removed)
            }
            ("index-of", 2) => {
                let Some(wanted) = self.atom(1) else {
                    return Some(Seq::Empty);
                };
                let atoms = self.atoms(0).into_iter().enumerate();
                let same = atoms.filter(|(_, atom)| self.machine.same(atom, &wanted));
                Seq::from(same.map(|(at, _)| Item::Whole(at as i64 + 1)).collect())
            }
            ("insert-before", 3) => {
                let mut all = self.arguments[0].clone().into_vec();
                let at = (self.number(1, 1) as usize).clamp(1, all.len() + 1) - 1;
                all.splice(at..at, self.arguments[2].clone().into_vec());
                Seq::from(all)
            }
            ("exactly-one" | "zero-or-one" | "one-or-more" | "unordered", 1) => self.arguments[0].clone(),
            ("deep-equal", 2) => {
                let (left, right) = (self.atoms(0), self.atoms(1));
                let mut pairs = left.iter().zip(&right);
                Seq::flag(left.len() == right.len() && pairs.all(|(a, b)| self.machine.same(a, b)))
            }
            _ => return None,
        })
    }

    /// The items of the first argument at the places that `is_in` picks, counted from 0.
    fn kept(&self, is_in: impl Fn(usize) -> bool) -> Seq {
        let items = self.arguments[0].items().iter().enumerate();
        Seq::from(
            items
                .filter(|(at, _)| is_in(*at))
                .map(|(_, item)| item.clone())
                .collect(),
        )
    }

    fn sorted(&self) -> Seq {
        let machine = self.machine;
        let mut all = self.atoms(0);
        if all.iter().all(Item::is_number) {
            all.sort_by(|a, b| machine.number_of(a).total_cmp(&machine.number_of(b)));
        } else {
            all.sort_by_cached_key(|atom| machine.string_of(atom));
        }
        Seq::from(all)
    }
}
