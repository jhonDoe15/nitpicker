//! The rules, in the order `Effects.run` runs them in the Java pass. The order matters: the loops of a method are
//! found when a rule first asks for them, with the I/O test that is set at that moment, and rows are reported in
//! rule order.
pub mod accumulator_copy;
pub mod loop_io;

use super::flow::program::Program;
use super::kinds::summaries::Summaries;
use super::report::Report;
use std::collections::HashMap;
use std::rc::Rc;

pub fn run(program: &Program, report: &mut Report, _options: &HashMap<String, String>) -> Rc<Summaries> {
    let summaries = Rc::new(Summaries::new());
    summaries.compute(program);
    let known = summaries.clone();
    program.set_io(Rc::new(move |program, flow, index| {
        flow.call(index).is_some_and(|call| known.kind(program, &call.owner, &call.name, &call.desc).is_some())
    }));
    loop_io::run(program, &summaries, report);
    accumulator_copy::run(program, report);
    summaries
}
