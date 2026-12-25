//! `SwallowedRollback` (#5931): inside a transaction a call fails, the failure marks the transaction for rollback,
//! and the code catches it and goes on, so the commit fails and everything is lost.
//!
//! Reported at the first call of a `try` that marks the transaction, when a handler that takes the failure goes on
//! and nothing later throws because of it. A failure marks the transaction when it leaves a method whose proxy
//! joins it and rolls it back, or comes from a write of JPA.
//!
//! Three things have to be shown by the code, and nothing is reported where one is not: which method a call runs
//! (`tx::targets`), which exception arrives (`failures::exceptions`), and which manager and propagation the
//! transaction has (`tx::managers`, `tx::templates`, `tx::attributes`).
mod after;
mod constants;
mod facts;
mod failures;
mod quiet;
mod tx;
mod walk;

use super::super::flow::program::Program;
use super::super::report::Report;

pub const RULE: &str = "SwallowedRollback";

pub fn run(program: &Program, report: &mut Report) {
    walk::Walk::new(program, report).run();
    quiet::run(program, report);
}
