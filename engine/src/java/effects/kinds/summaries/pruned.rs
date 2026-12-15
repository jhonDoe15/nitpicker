//! A call that passes a literal (`null`, `true`, `false`, a small int) to a method that tests it sees that method
//! without the branch the test skips, in the normal-path view only. The pruning rests on the body being the one
//! that runs, so it applies only to a method no class can override (`Program::sealed`); a parameter set again
//! before the test is no longer the literal (`literals::decide`).
use super::{Call, LONGEST, Sum, Summaries};
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::reach::reach;
use crate::java::effects::kinds::literals::{self, Fixed, Literal};
use crate::java::effects::kinds::targets::Target;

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
        let pruned = if self.normal && depth < DEEPEST { self.pruned(program, call, fixed, depth) } else { None };
        pruned.unwrap_or_else(|| self.of(program, &target.owner, &target.name, &target.desc))
    }

    /// The summary of the call's target worked out again from its sites, leaving out those a literal the call
    /// passes rules out; `None` when the call passes no literal or none rules anything out here or further down.
    fn pruned(&self, program: &Program, call: &Call, fixed: &[(u32, Literal)], depth: usize) -> Option<Sum> {
        let (flow, target) = (&call.flow, &call.target);
        flow.call(call.index).filter(|named| named.name == target.name && named.desc == target.desc)?;
        if !program.sealed(&target.owner, &target.name, &target.desc) {
            return None;
        }
        let passed = literals::passed(flow, call.index, &target.desc, fixed);
        if passed.is_empty() {
            return None;
        }
        let key = program::key(&target.owner, &target.name, &target.desc);
        let Target::Body(body) = &*self.targets.get(program, &key, &target.owner, &target.name, &target.desc) else {
            return None;
        };
        let callee = program.flow_by_key(&body.key).filter(|callee| body.home.is_none() && callee.analyzed())?;
        let sites = program.summary_sites.get()?.clone();
        let positions =
            self.positions.get_or_init(|| sites.iter().enumerate().map(|(at, (key, _))| (key.clone(), at)).collect());
        let (_, calls) = &sites[*positions.get(&body.key)?];
        let slot = |(position, literal): &(usize, Literal)| (callee.parameter_slot(*position), *literal);
        let fixed: Fixed = passed.iter().map(slot).collect();
        let reached = reach(&callee, &|index| literals::decide(&callee, index, &fixed));
        let outer = self.cut.replace(false);
        let mut sum = Sum::default();
        for site in calls.iter().filter(|site| !self.leaves_out(site)) {
            let inside = site.call.flow.id == callee.id;
            if inside && !reached.get(site.call.index).copied().unwrap_or(true) {
                self.cut.set(true);
                continue;
            }
            let found = self.at_in(program, &site.call, if inside { &fixed } else { &[] }, depth + 1);
            for (kind, path) in found.0 {
                if !sum.contains(&kind) && path.len() <= LONGEST {
                    sum.0.push((kind, path));
                }
            }
        }
        let cut = self.cut.replace(outer || self.cut.get());
        cut.then_some(sum)
    }
}
