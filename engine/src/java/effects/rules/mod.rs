//! The rules, in the order `Effects.run` runs them in the Java pass. The order matters: the loops of a method are
//! found when a rule first asks for them, with the I/O test that is set at that moment, and rows are reported in
//! rule order.
pub mod accumulator_copy;
pub mod dual_write;
pub mod held_scope;
pub mod loop_io;
pub mod retry_write;
pub mod static_access;
pub mod swallowed_rollback;
pub mod uncommitted_row;
pub mod unreachable_not_found;

use super::auth;
use super::deleted::{SoftDelete, in_memory, query_filter};
use super::flow::program::Program;
use super::futures;
use super::graphql::{self, schema};
use super::inheritance;
use super::jobs;
use super::jpa::{entities::Entities, lazy_relation};
use super::kinds::summaries::Summaries;
use super::left_out_day;
use super::lost_update;
use super::races;
use super::reactive;
use super::report::Report;
use super::request::{Module, trim};
use super::retries;
use super::rows::{projections, set_based};
use super::scopes::Scopes;
use super::stale;
use super::starts;
use std::rc::Rc;

/// The summaries a run worked out: of the kinds of I/O, of the writes a retry repeats when a rule asked for them,
/// and of the rows and messages of a dual write.
pub struct Sums {
    pub kinds: Rc<Summaries>,
    pub writes: Option<Summaries>,
    pub events: Summaries,
    pub starts: Option<Summaries>,
}

pub fn run(program: &Program, report: &mut Report, module: &Module, shared: bool) -> Sums {
    let roots: Vec<String> = module.main.iter().chain(&module.resources).cloned().collect();
    let list_types = schema::list_types(&roots);
    races::check_then_write::run(program, report);
    let summaries = Rc::new(Summaries::new());
    summaries.compute(program);
    let known = summaries.clone();
    program.set_io(Rc::new(move |program, flow, index| {
        flow.call(index)
            .is_some_and(|call| known.may(program, &call.owner, &call.name, &call.desc))
    }));
    // The loop rule alone leaves out the branches a literal argument rules out.
    let pruning = Summaries::pruning(loop_io::runs::classifier());
    pruning.compute(program);
    loop_io::run(program, &pruning, report);
    accumulator_copy::run(program, report);
    graphql::run(program, &summaries, list_types.as_ref(), report);
    let entities = Entities::new(&program.index, batch_fetch_size(module) > 1);
    lazy_relation::run(program, &entities, report);
    reactive::run(program, &summaries, report);
    let scopes = Scopes::new(program);
    held_scope::run(program, &summaries, &scopes, report);
    let writes = retry_write::run(program, &scopes, report);
    let events = dual_write::run(program, report);
    set_based::run(program, &scopes, report);
    projections::run(program, report);
    stale::run(program, &entities, &scopes, report);
    retries::run(program, &summaries, report);
    futures::run(program, &summaries, report);
    jobs::run(program, &summaries, report);
    let soft = SoftDelete::new(&program.index);
    let reported = query_filter::run(program, &soft, report);
    in_memory::run(program, &soft, &entities, &reported, report);
    auth::run(program, report);
    inheritance::run(program, report);
    static_access::run(program, &summaries, report);
    uncommitted_row::run(program, &summaries, &scopes, report);
    swallowed_rollback::run(program, report);
    unreachable_not_found::run(program, report);
    lost_update::run(program, report, &roots);
    left_out_day::run(program, report, shared);
    let starts = crate::engine::settings::debugging("effects-starts").then(|| {
        let found = starts::summaries(program);
        found.compute(program);
        starts::report(program, &found, report);
        found
    });
    Sums {
        kinds: summaries,
        writes,
        events,
        starts,
    }
}

/// `Effects.batchFetchSize`: an `int` option; zero when it is absent or no number.
fn batch_fetch_size(module: &Module) -> i32 {
    module
        .options
        .get("batchFetchSize")
        .and_then(|value| trim(value).parse().ok())
        .unwrap_or(0)
}
