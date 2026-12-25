//! A call that passes a literal (`null`, `true`, `false`, a small int) to a method that tests it sees that method
//! without the branch the test skips, in the pruning view only. The pruning rests on the body being the one that
//! runs, so it applies only to a method no class can override (`Program::sealed`); a parameter set again before the
//! test is no longer the literal (`literals::decide`). A handler stays reachable from its `try` (`flow::reach`).
use super::{Call, LONGEST, Seen, Sum, Summaries, Trace};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::reach::reach;
use crate::java::effects::kinds::literals::{self, Fixed, Literal};
use crate::java::effects::kinds::targets::Target;
use std::rc::Rc;

/// How many calls deep a literal is followed.
const DEEPEST: usize = 4;

impl Summaries {
    /// The summary of the method a call resolves to as that call sees it: without what the literals it passes
    /// rule out.
    pub fn reached(&self, program: &Program, call: &Call) -> Sum {
        self.reached_in(program, call, &[], 0)
    }

    pub(super) fn reached_in(&self, program: &Program, call: &Call, fixed: &[(u32, Literal)], depth: usize) -> Sum {
        let target = &call.target;
        let pruned = if self.pruning && depth < DEEPEST {
            self.pruned(program, call, fixed, depth)
        } else {
            None
        };
        pruned.unwrap_or_else(|| {
            let own = self.of(program, &target.owner, &target.name, &target.desc);
            self.with_replacing(program, call, own)
        })
    }

    /// The summary of the call's target worked out again from its sites, leaving out those a literal the call
    /// passes rules out; `None` when the call passes no literal or none rules anything out here or further down.
    /// Worked out once a round per target, literals and depth, with the summaries that read; a repeat reads them
    /// again, so the rounds still see when one of them grew. Each entry keeps its own reads (`Trace`), so a caller
    /// takes in those of the callees it reaches once each, not once per path to them, and a site shares them.
    fn pruned(&self, program: &Program, call: &Call, fixed: &[(u32, Literal)], depth: usize) -> Option<Sum> {
        let (flow, target) = (&call.flow, &call.target);
        flow.call(call.index)
            .filter(|named| named.name == target.name && named.desc == target.desc)?;
        if !program.sealed(&target.owner, &target.name, &target.desc) {
            return None;
        }
        let passed = literals::passed(flow, call.index, &target.desc, fixed);
        if passed.is_empty() {
            return None;
        }
        let key = program::key(&target.owner, &target.name, &target.desc);
        let Target::Body(body) = &*self
            .targets
            .get(program, &key, &target.owner, &target.name, &target.desc)
        else {
            return None;
        };
        let callee = program
            .flow_by_key(&body.key)
            .filter(|callee| body.home.is_none() && callee.analyzed())?;
        let slot = |(position, literal): &(usize, Literal)| (callee.parameter_slot(*position), *literal);
        let fixed: Fixed = passed.iter().map(slot).collect();
        let memo = (body.key.clone(), fixed, depth);
        let known = self.pruned.borrow().get(&memo).cloned();
        let (sum, seen) = match known {
            Some(known) => known,
            None => {
                let outer = self.trace.borrow_mut().as_mut().map(std::mem::take);
                let found = self.cut_sites(program, &callee, &body.key, &memo.1, depth);
                let own = std::mem::replace(&mut *self.trace.borrow_mut(), outer);
                let sum = found?;
                let seen: Rc<[Seen]> = own.map(Trace::flat).unwrap_or_default();
                self.pruned.borrow_mut().insert(memo, (sum.clone(), seen.clone()));
                (sum, seen)
            }
        };
        if let Some(trace) = self.trace.borrow_mut().as_mut() {
            trace.take_in(&seen);
        }
        self.cut.set(self.cut.get() || sum.is_some());
        sum
    }

    /// The callee's summary from the sites the literals leave reachable; the outer `None` when the callee has no
    /// sites, the inner one when nothing was cut.
    fn cut_sites(
        &self,
        program: &Program,
        callee: &Rc<MethodFlow>,
        key: &str,
        fixed: &Fixed,
        depth: usize,
    ) -> Option<Option<Sum>> {
        let sites = program.summary_sites.get()?.clone();
        let positions = self.positions.get_or_init(|| {
            sites
                .iter()
                .enumerate()
                .map(|(at, (key, ..))| (key.clone(), at))
                .collect()
        });
        let (_, calls, spared) = &sites[*positions.get(key)?];
        let reached = reach(callee, &|index| literals::decide(callee, index, fixed));
        let outer = self.cut.replace(false);
        let mut sum = Sum::default();
        for (call, _) in calls.iter().zip(spared).filter(|(_, spared)| !**spared) {
            let inside = call.flow.id == callee.id;
            if inside && !reached.get(call.index).copied().unwrap_or(true) {
                self.cut.set(true);
                continue;
            }
            let found = self.at_in(program, call, if inside { fixed } else { &[] }, depth + 1);
            for (kind, path) in found.0 {
                if !sum.contains(&kind) && path.len() <= LONGEST {
                    sum.0.push((kind, path));
                }
            }
        }
        let cut = self.cut.replace(outer);
        Some(cut.then_some(sum))
    }
}
