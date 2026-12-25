//! `rules/RetryWrite.java`: `RetryWithoutIdempotency`, a payment, a plain insert or a message without a
//! deduplication id sent inside a retry.
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::imports::Which;
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::report::Report;
use crate::java::effects::scopes::Scopes;
use crate::java::effects::writes::unsafe_writes::{self, INSERT, MESSAGE, PAYMENT};

pub const RULE: &str = "RetryWithoutIdempotency";
const ORDER: &[&str] = &[PAYMENT, INSERT, MESSAGE];

/// The writes each method reaches that a second attempt repeats.
pub fn writes(program: &Program) -> Summaries {
    let writes = Summaries::with(Which::Writes, Box::new(unsafe_writes::direct));
    writes.compute(program);
    writes
}

/// Gives back the summaries of the writes when the module has a retry and so needed them.
pub fn run(program: &Program, scopes: &Scopes<'_>, report: &mut Report) -> Option<Summaries> {
    let retries = scopes.retries();
    if retries.is_empty() {
        return None;
    }
    let writes = writes(program);
    for scope in retries {
        for call in scopes.sites(&scope) {
            if *call.target.owner == *call.flow.owner_name() && program.anonymous(&call.target.owner) {
                continue;
            }
            let found = writes.at(program, &call);
            let Some((write, path)) = ORDER
                .iter()
                .find_map(|write| found.get(write).map(|path| (*write, path)))
            else {
                continue;
            };
            let detail = format!("{}|{}|{}", call.flow.name, scope.label, path.join(">"));
            let extra = vec![
                ("scope", scope.label.clone().into()),
                ("holder", scope.flow.name.clone().into()),
                ("write", write.into()),
                ("path", (**path).clone().into()),
            ];
            report.add(RULE, &call.flow, call.index, detail, extra);
        }
    }
    Some(writes)
}
