use super::{Expr, Exprs, Id, Place};
use rustc_hash::{FxHashMap, FxHashSet};

pub struct Rewrite<'r> {
    pub slots: &'r FxHashMap<u32, Id>,
    pub call: Option<Place>,
}

impl Exprs {
    pub fn rewrite(&self, id: Id, with: &Rewrite) -> Id {
        self.rewritten(id, with, &mut FxHashMap::default())
    }

    fn rewritten(&self, id: Id, with: &Rewrite, done: &mut FxHashMap<Id, Id>) -> Id {
        if let Some(known) = done.get(&id) {
            return *known;
        }
        let mut again = |inner: &Id| self.rewritten(*inner, with, done);
        let made = match self.get(id) {
            Expr::Parameter(slot) => with.slots.get(&slot).copied().unwrap_or(super::UNKNOWN),
            Expr::Field { of, class, name } => {
                let of = again(&of);
                self.add(Expr::Field { of, class, name })
            }
            Expr::Step { name, of } => {
                let of: Vec<Id> = of.iter().map(again).collect();
                self.step(&name, &of)
            }
            Expr::Call { place, of } => {
                let of = of.iter().map(again).collect();
                self.add(Expr::Call { place, of })
            }
            Expr::LastDay(day) => {
                let day = again(&day);
                self.add(Expr::LastDay(day))
            }
            Expr::LeftOut(day) => {
                let day = again(&day);
                self.add(Expr::LeftOut(day))
            }
            Expr::Midnight { day, place } => {
                let place = with.call.filter(|_| self.is_given(day)).unwrap_or(place);
                let day = again(&day);
                self.add(Expr::Midnight { day, place })
            }
            Expr::Any(ways) => {
                let ways: Vec<Id> = ways.iter().map(again).collect();
                self.any(ways)
            }
            _ => id,
        };
        done.insert(id, made);
        made
    }

    fn is_given(&self, day: Id) -> bool {
        let (mut open, mut seen) = (vec![day], FxHashSet::default());
        while let Some(next) = open.pop() {
            if !seen.insert(next) {
                continue;
            }
            match self.get(next) {
                Expr::Parameter(_) => return true,
                Expr::Field { .. } => {}
                other => open.extend(other.inner()),
            }
        }
        false
    }
}
