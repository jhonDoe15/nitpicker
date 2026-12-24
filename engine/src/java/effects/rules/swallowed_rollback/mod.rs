//! `SwallowedRollback` (#5931): inside a transaction a call fails, the failure marks the transaction for rollback,
//! and the code catches it and goes on, so the commit fails and everything is lost.
//!
//! Reported at the first call of a `try` that marks the transaction, when a handler that takes the failure goes on
//! and nothing later throws because of it. A failure marks the transaction when it leaves a method whose proxy
//! joins it and rolls it back, or comes from a write of JPA. Whatever the code does not show is left out: a
//! transaction opened by hand, a failure only a library shows, and a receiver that may or may not have a proxy.
mod constants;
mod failures;
mod handlers;
mod leaks;
mod tx;
mod walk;

use super::super::flow::program::Program;
use super::super::kinds::summaries::Summaries;
use super::super::report::Report;

pub const RULE: &str = "SwallowedRollback";

pub fn run(program: &Program, kinds: &Summaries, report: &mut Report) {
    walk::Walk::new(program, kinds, report).run();
}
