//! What a broken clause teaches: a clause that rules out the choices behind it, wherever they are made again.
use super::{Lit, Sat, TRUE};

impl Sat {
    /// The clause that the broken one teaches, its newest literal first, and the level it takes hold at.
    pub(super) fn lesson(&mut self, broken: usize) -> (Vec<Lit>, usize) {
        let mut seen = vec![false; self.values.len()];
        let mut lesson = vec![TRUE];
        let (mut open, mut reason, mut place) = (0usize, broken, self.trail.len());
        let mut met = Vec::new();
        loop {
            for literal in &self.clauses[reason].literals {
                let variable = literal.variable();
                if seen[variable] || self.levels[variable] == 0 || self.value(*literal) == Some(true) {
                    continue;
                }
                seen[variable] = true;
                met.push(variable);
                if self.levels[variable] == self.starts.len() {
                    open += 1;
                } else {
                    lesson.push(*literal);
                }
            }
            let implied = loop {
                place -= 1;
                if seen[self.trail[place].variable()] {
                    break self.trail[place];
                }
            };
            open -= 1;
            if open == 0 {
                lesson[0] = !implied;
                break;
            }
            reason = self.reasons[implied.variable()].expect("only the choice of a level has no reason");
        }
        met.sort_unstable_by_key(|variable| self.bumped[*variable]);
        for variable in met {
            self.bump(variable);
        }
        let follows = |literal: &Lit| {
            let reason = self.reasons[literal.variable()];
            let known = |other: &Lit| seen[other.variable()] || self.levels[other.variable()] == 0;
            reason.is_some_and(|reason| self.clauses[reason].literals.iter().all(known))
        };
        let rest = lesson[1..].iter().filter(|literal| !follows(literal));
        let mut short: Vec<Lit> = lesson[..1].iter().chain(rest).copied().collect();
        let newest = (1..short.len()).max_by_key(|index| self.levels[short[*index].variable()]);
        let level = newest.map_or(0, |index| {
            short.swap(1, index);
            self.levels[short[1].variable()]
        });
        (short, level)
    }
}
