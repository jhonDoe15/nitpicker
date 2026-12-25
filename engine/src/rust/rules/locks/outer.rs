use super::methods::{Facts, Held, Method};
use super::takes::{How, Take};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const DEEPEST: usize = 200;

type Name<'f> = (&'f Path, &'f str);

struct Site<'f> {
    caller: Option<Name<'f>>,
    around: Vec<Take>,
}

#[derive(Default)]
pub struct Callers<'f> {
    methods: HashMap<Name<'f>, Option<&'f Method>>,
    sites: HashMap<Name<'f>, Vec<Site<'f>>>,
    always: RefCell<HashMap<Name<'f>, Option<Vec<Take>>>>,
}

impl<'f> Callers<'f> {
    pub fn of(files: impl Iterator<Item = &'f Facts>) -> Callers<'f> {
        let mut callers = Callers::default();
        for facts in files {
            let package = facts.package.as_path();
            for method in &facts.methods {
                callers
                    .methods
                    .entry((package, &method.id))
                    .and_modify(|kept| *kept = None)
                    .or_insert(Some(method));
            }
            for site in &facts.sites {
                let around = if site.apart {
                    Vec::new()
                } else {
                    covering(facts, &site.caller, usize::MAX, site.at)
                };
                let caller = (!site.apart).then_some((package, site.caller.as_str()));
                callers
                    .sites
                    .entry((package, &site.target))
                    .or_default()
                    .push(Site { caller, around });
            }
        }
        callers
    }

    pub fn method(&self, facts: &'f Facts, held: &'f Held) -> Option<&'f Method> {
        self.methods
            .get(&(facts.package.as_path(), held.method.as_str()))
            .copied()
            .flatten()
    }

    pub fn alone(&self, facts: &'f Facts, held: &'f Held) -> bool {
        self.runs_alone((&facts.package, &held.method), &mut HashSet::new())
    }

    pub fn around(&self, facts: &'f Facts, held: &'f Held, at: usize) -> Vec<Take> {
        let mut around = covering(facts, &held.method, held.take.at, at);
        around.extend(self.always((&facts.package, &held.method), 0).unwrap_or_default());
        around
    }

    fn runs_alone(&self, first: Name<'f>, seen: &mut HashSet<Name<'f>>) -> bool {
        let mut waiting = vec![first];
        while let Some(name) = waiting.pop() {
            let Some(method) = self.methods.get(&name).copied().flatten() else {
                return false;
            };
            if !method.shared || !seen.insert(name) {
                continue;
            }
            let Some(sites) = self.sites.get(&name).filter(|_| method.private) else {
                return false;
            };
            for site in sites {
                let Some(caller) = site.caller else { return false };
                waiting.push(caller);
            }
        }
        true
    }

    fn always(&self, name: Name<'f>, depth: usize) -> Option<Vec<Take>> {
        if let Some(known) = self.always.borrow().get(&name) {
            return known.clone();
        }
        let private = self
            .methods
            .get(&name)
            .copied()
            .flatten()
            .is_some_and(|method| method.private);
        let Some(sites) = self.sites.get(&name).filter(|_| private && depth < DEEPEST) else {
            return Some(Vec::new());
        };
        self.always.borrow_mut().insert(name, None);
        let mut common: Option<Vec<Take>> = None;
        for site in sites {
            if site
                .caller
                .is_some_and(|caller| self.runs_alone(caller, &mut HashSet::new()))
            {
                continue;
            }
            let Some(outer) = site
                .caller
                .map_or(Some(Vec::new()), |caller| self.always(caller, depth + 1))
            else {
                continue;
            };
            let here: Vec<Take> = site.around.iter().cloned().chain(outer).collect();
            common = Some(match common {
                None => here,
                Some(before) => before.iter().filter_map(|lock| weaker(lock, &here)).collect(),
            });
        }
        self.always.borrow_mut().insert(name, common.clone());
        common
    }
}

fn covering(facts: &Facts, method: &str, before: usize, at: usize) -> Vec<Take> {
    let held = facts.held.iter().map(|lock| (&lock.method, &lock.take, &lock.live));
    let guards = facts.guards.iter().map(|lock| (&lock.method, &lock.take, &lock.live));
    let covers = |(of, take, live): &(&String, &Take, &std::ops::Range<usize>)| {
        *of == method && take.at < before && live.contains(&at) && (before == usize::MAX || live.contains(&before))
    };
    held.chain(guards)
        .filter(covers)
        .map(|(_, take, _)| take.clone())
        .collect()
}

fn weaker(lock: &Take, others: &[Take]) -> Option<Take> {
    let same: Vec<&Take> = others.iter().filter(|other| other.path == lock.path).collect();
    let read = same.iter().all(|other| other.how == How::Read);
    let how = if read { How::Read } else { lock.how };
    (!same.is_empty()).then(|| Take { how, ..lock.clone() })
}

pub fn excludes(one: &Take, other: &Take) -> bool {
    one.path == other.path && !(one.how == How::Read && other.how == How::Read)
}
