//! A function that calls itself, directly or through others, for what it reached from its own arguments.
use super::apart::are_apart;
use super::{MAX_FUNCTIONS, Passed, Searches, Target, goes_deeper};
use crate::typescript::unchanged_search::code::{Id, Kind, Part};
use crate::typescript::unchanged_search::flow::trace::{EACH, FOUND, LOOKED_UP, NAMED, Origin, Trail};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// A parameter of a function on the way, with the trail that leads to it from the function in question.
type State = (Target, usize, Trail);

impl Searches<'_> {
    /// The functions that a function leads to, with the calls that each one makes.
    fn reached(&self, target: Target) -> HashMap<Target, Rc<Vec<Passed>>> {
        let mut found: HashMap<Target, Rc<Vec<Passed>>> = HashMap::new();
        let mut left = vec![target];
        while let Some(next) = left.pop() {
            if found.contains_key(&next) || found.len() >= MAX_FUNCTIONS || self.flow.world.is_spent() {
                continue;
            }
            let passed = self.passed(next);
            left.extend(passed.iter().map(|passed| passed.to));
            found.insert(next, Rc::new(passed));
        }
        found
    }

    /// The member that an argument is, such as `left` in `total(branch.left)`.
    fn member(&self, module: usize, id: Id) -> Option<String> {
        let code = self.flow.world.module(module);
        match code.kind(id) {
            Kind::Member { name, .. } => Some(name.clone()),
            Kind::Name(symbol) => code.symbols[*symbol]
                .sources
                .iter()
                .find_map(|source| match source.path.last() {
                    Some(Part::Named(name)) => Some(name.clone()),
                    _ => None,
                }),
            _ => None,
        }
    }

    /// The function calls itself for two members or more in one run, as a walk over a binary tree does.
    fn branches(&self, target: Target, calls: &[Passed]) -> BTreeSet<Origin> {
        let mut members: BTreeMap<Origin, Vec<(Id, String)>> = BTreeMap::new();
        for passed in calls.iter().filter(|passed| passed.to == target) {
            let Some(call) = passed.call else { continue };
            for (_, id, trails) in &passed.given {
                let Some(name) = self.member(target.0, *id) else {
                    continue;
                };
                for trail in trails
                    .iter()
                    .filter(|trail| trail.steps & (NAMED | EACH | LOOKED_UP) == NAMED)
                {
                    members.entry(trail.origin).or_default().push((call, name.clone()));
                }
            }
        }
        let code = self.flow.world.module(target.0);
        let both = |(one, name): &(Id, String), (other, second): &(Id, String)| {
            one != other && name != second && !are_apart(&code, *one, *other)
        };
        members.retain(|_, calls| calls.iter().any(|one| calls.iter().any(|other| both(one, other))));
        members.into_keys().collect()
    }

    pub fn recursions(&self, target: Target) -> BTreeSet<Origin> {
        let reached = self.reached(target);
        let Some(calls) = reached.get(&target) else {
            return BTreeSet::new();
        };
        let is_called = reached
            .values()
            .any(|calls| calls.iter().any(|passed| passed.to == target));
        if !is_called {
            return BTreeSet::new();
        }
        let mut over = self.branches(target, calls);
        let parameters = self.flow.world.module(target.0).function(target.1).parameters.len();
        let start = (0..parameters).map(|index| {
            (
                target,
                index,
                Trail {
                    origin: Origin::Parameter(target.0, target.1, index),
                    steps: 0,
                },
            )
        });
        let mut left: Vec<State> = start.collect();
        for (from, calls) in &reached {
            let given = calls
                .iter()
                .flat_map(|passed| passed.given.iter().map(|given| (passed.to, given)));
            for (to, (index, _, trails)) in given {
                let own = |trail: &&Trail| match trail.origin {
                    Origin::Parameter(home, function, _) => (home, function) != *from,
                    _ => true,
                };
                left.extend(trails.iter().filter(own).map(|trail| (to, *index, *trail)));
            }
        }
        let mut seen: HashSet<State> = left.iter().copied().collect();
        for (at, index, trail) in &left {
            self.closes(target, *at, *index, *trail, &mut over);
        }
        while let Some((at, index, trail)) = left.pop() {
            for passed in reached.get(&at).iter().flat_map(|calls| calls.iter()) {
                for (place, _, trails) in &passed.given {
                    let mine = Origin::Parameter(at.0, at.1, index);
                    for step in trails.iter().filter(|step| step.origin == mine) {
                        let next = Trail {
                            origin: trail.origin,
                            steps: trail.steps | step.steps,
                        };
                        self.closes(target, passed.to, *place, next, &mut over);
                        if self.flow.world.step() && seen.insert((passed.to, *place, next)) {
                            left.push((passed.to, *place, next));
                        }
                    }
                }
            }
        }
        over
    }

    /// Back at the function in question: did the way there lead deeper into the graph?
    fn closes(&self, target: Target, at: Target, index: usize, trail: Trail, over: &mut BTreeSet<Origin>) {
        let same = trail.origin == Origin::Parameter(target.0, target.1, index);
        let climbs = trail.steps & FOUND != 0 && !same;
        if at == target && (goes_deeper(trail.steps) || climbs) {
            over.insert(trail.origin);
        }
    }
}
