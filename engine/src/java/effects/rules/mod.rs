//! The rules, in the order `Effects.run` runs them in the Java pass. The order matters: the loops of a method are
//! found when a rule first asks for them, with the I/O test that is set at that moment, and rows are reported in
//! rule order.
pub mod accumulator_copy;
pub mod dual_write;
pub mod held_scope;
pub mod loop_io;
pub mod retry_write;

use super::flow::program::Program;
use super::futures;
use super::jobs;
use super::kinds::summaries::Summaries;
use super::races;
use super::report::Report;
use super::retries;
use super::scopes::Scopes;
use std::collections::HashMap;
use std::rc::Rc;

pub fn run(program: &Program, report: &mut Report, _options: &HashMap<String, String>) -> Rc<Summaries> {
    races::check_then_write::run(program, report);
    let summaries = Rc::new(Summaries::new());
    summaries.compute(program);
    let known = summaries.clone();
    program.set_io(Rc::new(move |program, flow, index| {
        flow.call(index).is_some_and(|call| known.kind(program, &call.owner, &call.name, &call.desc).is_some())
    }));
    loop_io::run(program, &summaries, report);
    accumulator_copy::run(program, report);
    let scopes = Scopes::new(program);
    held_scope::run(program, &summaries, &scopes, report);
    retry_write::run(program, &scopes, report);
    dual_write::run(program, report);
    retries::run(program, &summaries, report);
    futures::run(program, &summaries, report);
    jobs::run(program, &summaries, report);
    summaries
}
