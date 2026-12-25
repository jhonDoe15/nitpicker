use super::super::facts::{Act, Facts, Fate, Helper, Lent, Place, Statement, Transaction};
use super::message::Lost;
use std::collections::{HashMap, HashSet};

pub struct Inner {
    pub place: Place,
    pub lost: Option<Lost>,
}

pub struct Helpers<'a> {
    by_path: HashMap<(&'a str, usize), Vec<&'a Helper>>,
    by_name: HashMap<(&'a str, usize, usize), Vec<&'a Helper>>,
}

impl<'a> Helpers<'a> {
    pub fn of(facts: &'a [Facts]) -> Helpers<'a> {
        let mut found = Helpers { by_path: HashMap::new(), by_name: HashMap::new() };
        for helper in facts.iter().flat_map(|facts| &facts.helpers) {
            if let Some(path) = &helper.path {
                found.by_path.entry((path, helper.position)).or_default().push(helper);
            }
            found.by_name.entry((&helper.name, helper.position, helper.count)).or_default().push(helper);
        }
        found
    }

    fn get(&self, lent: &Lent) -> Option<&'a Helper> {
        let by_path = lent.path.as_deref().and_then(|path| self.by_path.get(&(path, lent.position)));
        let found = by_path.or_else(|| self.by_name.get(&(lent.name.as_str(), lent.position, lent.count)))?;
        match found.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    pub fn writes(&self, one: &Statement, depth: usize) -> bool {
        match &one.act {
            Act::Run { writes } => *writes,
            Act::Lent(lent) if depth > 0 => {
                let helper = self.get(lent);
                helper.is_some_and(|helper| helper.statements.iter().any(|inner| self.writes(inner, depth - 1)))
            }
            _ => false,
        }
    }

    pub fn fails(&self, lent: &Lent, depth: usize) -> bool {
        self.get(lent).filter(|helper| helper.gives_result).is_some_and(|helper| {
            helper.statements.iter().any(|inner| {
                inner.fate == Fate::Passed
                    && match &inner.act {
                        Act::Run { .. } => true,
                        Act::Lent(lent) => depth > 0 && self.fails(lent, depth - 1),
                        Act::Opaque => false,
                    }
            })
        })
    }

    pub fn surfaces(&self, lent: &Lent, depth: usize) -> bool {
        let Some(helper) = self.get(lent) else { return true };
        helper.statements.iter().filter(|inner| inner.fate != Fate::Dropped).any(|inner| match &inner.act {
            Act::Lent(lent) => depth == 0 || self.surfaces(lent, depth - 1),
            _ => true,
        })
    }

    pub fn dropped_in(&self, lent: &Lent, is_ignored: bool, depth: usize) -> Vec<Inner> {
        let Some(helper) = self.get(lent).filter(|_| depth > 0) else { return Vec::new() };
        let mut found = Vec::new();
        for (at, one) in helper.statements.iter().enumerate() {
            let own = || {
                let writes = |other: &&usize| self.writes(&helper.statements[**other], depth);
                let before = one.others.iter().find(writes).map(|other| helper.statements[*other].place.clone());
                before.map(Lost::At).or_else(|| one.passes.iter().find(writes).map(|_| Lost::OtherPasses))
            };
            let surfaces = |unless: &[usize]| {
                unless.iter().any(|at| match &helper.statements[*at].act {
                    Act::Lent(lent) => self.surfaces(lent, depth),
                    _ => true,
                })
            };
            let is_dropped = one.fate == Fate::Dropped && one.failed.returns || one.fate == Fate::Told && is_ignored;
            let is_statement = match &one.act {
                Act::Run { .. } => true,
                Act::Lent(lent) => self.fails(lent, depth),
                Act::Opaque => false,
            };
            if is_dropped && is_statement && !surfaces(&one.failed.unless) {
                found.push(Inner { place: one.place.clone(), lost: own() });
            }
            let Act::Lent(next) = &one.act else { continue };
            if one.worked.returns && !surfaces(&one.worked.unless) {
                let deeper = self.dropped_in(next, one.ignored, depth - 1);
                found.extend(deeper.into_iter().map(|inner| Inner { lost: inner.lost.or_else(own), ..inner }));
            }
        }
        found
    }

    pub fn lent_a_transaction(&self, transactions: &[&Transaction]) -> HashSet<(Place, usize)> {
        let mut found = HashSet::new();
        let mut waiting: Vec<&Lent> = Vec::new();
        let lent = |statements: &'a [Statement]| {
            statements.iter().filter_map(|one| match &one.act {
                Act::Lent(lent) => Some(lent),
                _ => None,
            })
        };
        for transaction in transactions {
            for one in &transaction.statements {
                if let Act::Lent(lent) = &one.act {
                    waiting.push(lent);
                }
            }
        }
        while let Some(next) = waiting.pop() {
            let Some(helper) = self.get(next) else { continue };
            if found.insert((helper.place.clone(), helper.position)) {
                waiting.extend(lent(&helper.statements));
            }
        }
        found
    }
}
