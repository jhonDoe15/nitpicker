mod helpers;
pub mod message;

use super::facts::{Act, Facts, Fate, Place, Reach, Statement, Transaction};
use crate::engine::finding::Finding;
use helpers::{Helpers, Inner};
use message::{Lost, message};
use std::collections::HashSet;

const DEPTH: usize = 4;

struct Join<'a> {
    helpers: Helpers<'a>,
    reported: HashSet<Place>,
    out: Vec<Finding>,
}

fn is_inside(reach: &Reach) -> Option<&Place> {
    reach.commit.as_ref()
}

impl Join<'_> {
    fn report(&mut self, rule: &str, place: &Place, text: String) {
        if self.reported.insert(place.clone()) {
            self.out.push(Finding {
                file: place.file.clone(),
                line: place.line,
                column: place.column,
                rule: rule.to_string(),
                message: text,
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }

    fn is_sure(&self, statements: &[Statement], reach: &Reach) -> bool {
        !self.helpers.ends(statements, &reach.unless, DEPTH)
    }

    fn lost(&self, statements: &[Statement], at: usize) -> Option<Lost> {
        let writes = |other: &&usize| self.helpers.writes(&statements[**other], DEPTH);
        let one = &statements[at];
        if let Some(other) = one.others.iter().find(writes) {
            return Some(Lost::At(statements[*other].place.clone()));
        }
        one.passes.iter().find(writes).map(|_| Lost::OtherPasses)
    }

    fn check(&mut self, rule: &str, transaction: &Transaction) {
        let statements = &transaction.statements;
        let left_out = self.helpers.left_out(statements, DEPTH);
        for (at, one) in statements.iter().enumerate().filter(|(at, _)| !left_out[*at]) {
            let lost = self.lost(statements, at);
            let drops_it = match &one.act {
                Act::Run { .. } => true,
                Act::Lent(lent) => self.helpers.fails(lent, DEPTH),
                Act::Opaque => false,
            };
            if one.fate == Fate::Dropped
                && drops_it
                && self.is_sure(statements, &one.failed)
                && let (Some(commit), Some(lost)) = (is_inside(&one.failed), &lost)
            {
                self.report(rule, &one.place, message(transaction, commit, lost, &one.place, false));
            }
            let (Act::Lent(lent), Some(commit)) = (&one.act, is_inside(&one.worked)) else {
                continue;
            };
            if !self.is_sure(statements, &one.worked) {
                continue;
            }
            for Inner { place, lost: own } in self.helpers.dropped_in(lent, one.ignored, DEPTH).iter().cloned() {
                if let Some(lost) = lost.clone().or(own) {
                    self.report(rule, &place, message(transaction, commit, &lost, &place, true));
                }
            }
        }
    }
}

pub fn findings(rule: &str, facts: &[Facts], out: &mut Vec<Finding>) {
    let helpers = Helpers::of(facts);
    let mut transactions: Vec<&Transaction> = facts.iter().flat_map(|facts| &facts.transactions).collect();
    let lent = helpers.lent_a_transaction(&transactions);
    transactions.retain(|transaction| transaction.lent_to.as_ref().is_none_or(|holder| !lent.contains(holder)));
    let mut join = Join {
        helpers,
        reported: HashSet::new(),
        out: Vec::new(),
    };
    for transaction in transactions {
        join.check(rule, transaction);
    }
    out.append(&mut join.out);
}
