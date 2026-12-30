//! The rules on the design of a project, whatever its language: how its types and callables use each other.
mod calls;
mod decisions;
pub mod facts;
mod index;
mod results;
mod state;
mod surface;
#[cfg(test)]
mod tests;

use super::exceptions::Exceptions;
use super::rows::Row;
use super::rows::ruled::RuleRows;
use calls::{contracts, forwarding, pass_through, protocols};
use facts::{Contract, Facts};
use index::Index;
use rayon::prelude::*;
use surface::{clumps, consumers, refused};

/// The rules whose findings fail a check. The others only report.
const FAILING: [&str; 4] = [state::ESCAPE, contracts::RULE, results::UNREAD, results::NEEDLESS];

/// What a rule reads.
struct Project<'f> {
    facts: &'f Facts,
    index: Index<'f>,
    contracts: &'f [Contract],
}

type Rule = (&'static str, fn(&Project) -> Vec<Row>);

const RULES: [Rule; 16] = [
    (state::ESCAPE, |project| state::escapes(&project.index)),
    (state::THREADING, |project| state::threads(&project.index)),
    (protocols::RULE, |project| protocols::repeated(&project.index)),
    (contracts::RULE, |project| {
        contracts::broken(&project.index, project.contracts)
    }),
    (forwarding::RULE, |project| forwarding::chains(&project.index)),
    (consumers::RULE, |project| consumers::groups(&project.index)),
    (clumps::RULE, |project| clumps::clumps(&project.index)),
    (decisions::REPEATED, |project| {
        decisions::repeated_policies(&project.index)
    }),
    (decisions::FOREIGN, |project| decisions::foreign_state(&project.index)),
    (refused::RULE, |project| refused::members(&project.index)),
    (pass_through::RULE, |project| pass_through::wrappers(&project.index)),
    (results::SHALLOW, |project| results::shallow_modules(project.facts)),
    (results::UNUSED, |project| results::unused_results(project.facts)),
    (results::NEEDLESS, |project| results::needless_parameters(project.facts)),
    (results::STEP, |project| results::repeated_steps(project.facts)),
    (results::UNREAD, |project| results::unread_fields(project.facts)),
];

/// The findings of the rules a language asks for.
pub fn findings(
    facts: &Facts,
    contracts: &[Contract],
    exceptions: &Exceptions,
    is_asked: impl Fn(&str) -> bool + Sync,
) -> Vec<Row> {
    let project = Project {
        facts,
        index: Index::new(facts),
        contracts,
    };
    let found: Vec<Vec<Row>> = (RULES.par_iter())
        .filter(|(rule, _)| is_asked(rule))
        .map(|(_, judge)| judge(&project))
        .collect();
    let mut ruled = RuleRows::new(exceptions, |rule| !FAILING.contains(&rule));
    (found.into_iter().flatten()).filter_map(|row| ruled.row(row)).collect()
}
