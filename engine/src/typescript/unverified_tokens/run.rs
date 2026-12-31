//! Runs every way into the project: the gates first, then the handler, and keeps what was trusted unverified.
mod gates;

use super::entries::Chain;
use super::judge::{Candidate, Judge};
use crate::typescript::value_flow::{Machine, Project};

pub fn chains<'a>(project: &mut Project<'a>, chains: &[Chain<'a>]) -> Vec<Candidate> {
    let mut judge = Judge::default();
    let mut found = Vec::new();
    for chain in chains {
        judge.start();
        let frame = (chain.main.module, oxc_ast::ast::Span::default());
        let mut machine = Machine::new(project, &mut judge, frame);
        machine.rules.verified.all = chain.unreadable;
        for gate in &chain.gates {
            gates::gate(&mut machine, gate);
        }
        gates::main(&mut machine, &chain.main, chain.answer);
        let verified = &judge.verified;
        let open = judge
            .candidates
            .iter()
            .filter(|one| !one.superseded && !one.checked && !verified.covers(&one.tokens))
            .filter(|one| one.trusts.iter().any(|trust| !one.header || trust.claim.is_some()));
        found.extend(open.cloned());
    }
    found
}
