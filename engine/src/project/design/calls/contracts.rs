//! `protocol-contract`: a call that breaks a lifecycle the project lists in `protocols`.
use super::{Received, received};
use crate::project::design::facts::{Call, Callable, Contract, Type};
use crate::project::design::index::{Index, grouped, quoted};
use crate::project::rows::Row;
use rustc_hash::FxHashMap;

pub const RULE: &str = "protocol-contract";

/// The calls on one value whose type has a contract.
struct Governed<'f, 'c> {
    caller: &'f Callable,
    calls: Vec<Received<'f>>,
    subject: &'f Type,
    contract: &'c Contract,
}

fn governing<'f, 'c>(
    calls: &[Received<'f>],
    contracts: &'c [Contract],
    index: &Index<'f>,
) -> Option<(&'f Type, &'c Contract)> {
    let types = calls.iter().flat_map(|received| index.lineage(received.owner));
    let contract_of = |subject: &Type| {
        contracts
            .iter()
            .find(|contract| contract.of == subject.name || contract.of == subject.id)
    };
    types
        .into_iter()
        .find_map(|subject| Some((subject, contract_of(subject)?)))
}

/// A conditional around a call and the arm the call is in.
fn conditional_and_arm(marker: &String) -> (&str, &str) {
    marker.split_once(':').unwrap_or((marker, ""))
}

/// Whether two calls are in different arms of one conditional.
fn exclusive(first: &Call, second: &Call) -> bool {
    let arms: FxHashMap<&str, &str> = second.branch.iter().map(conditional_and_arm).collect();
    (first.branch.iter().map(conditional_and_arm))
        .any(|(conditional, arm)| arms.get(conditional).is_some_and(|other| *other != arm))
}

impl Governed<'_, '_> {
    /// Whether the value outlives the caller: a field, or what the caller returns.
    fn is_handed_over(&self, index: &Index) -> bool {
        let receiver = self.calls[0].receiver;
        let returned = self.caller.returns.as_deref().and_then(|id| index.find_type(id));
        receiver.starts_with("this.")
            || receiver.starts_with("self.")
            || returned.is_some_and(|returned| index.lineage(returned).iter().any(|above| above.id == self.subject.id))
    }

    fn row(&self, kind: &str, step: &Received, rest: &str, index: &Index) -> Row {
        let (caller, symbol) = (self.caller, index.name(self.caller));
        let message = format!("{symbol} calls `{}.{}` {rest}", step.receiver, step.member.name);
        let identity = format!("{}|{}|{kind}:{}", caller.id, step.receiver, step.member.name);
        Row::enforceable(RULE, &caller.file, identity, message)
            .symbol(symbol)
            .line(step.call.line)
    }

    fn violations(&self, index: &Index) -> Vec<Row> {
        let Contract { open, close, steps, .. } = self.contract;
        let Some(at) = self.calls.iter().position(|step| open.contains(&step.member.name)) else {
            return Vec::new();
        };
        let (opened, subject) = (&self.calls[at], &self.subject.name);
        let is_closed = self.is_handed_over(index)
            || (self.calls.iter()).any(|step| close.contains(&step.member.name) && step.call.cleanup);
        let unclosed = (!is_closed).then(|| {
            let rest = format!(
                "but closes {subject} with {} on no exit path that always runs. The `protocols` contract for \
                 {subject} needs the close in a finally block (or with, use, try-with-resources, using), or one \
                 operation that owns both steps.",
                quoted(close),
            );
            self.row("unclosed", opened, &rest, index)
        });
        let early = (self.calls[..at].iter())
            .filter(|step| steps.contains(&step.member.name) && !exclusive(step.call, opened.call))
            .map(|step| {
                let first = &opened.member.name;
                let rest = format!(
                    "before `{first}`, which the `protocols` contract for {subject} requires first. Call `{first}` \
                     before it."
                );
                self.row("early", step, &rest, index)
            });
        unclosed.into_iter().chain(early).collect()
    }
}

pub fn broken(index: &Index, contracts: &[Contract]) -> Vec<Row> {
    if contracts.is_empty() {
        return Vec::new();
    }
    let values = (index.callables.iter()).flat_map(|caller| {
        let calls = received(caller, index).into_iter();
        let values = grouped(calls.map(|(_, received)| (received.receiver, received)));
        values.into_iter().map(move |calls| (*caller, calls))
    });
    values
        .filter_map(|(caller, calls)| {
            let (subject, contract) = governing(&calls, contracts, index)?;
            Some(Governed {
                caller,
                calls,
                subject,
                contract,
            })
        })
        .flat_map(|governed| governed.violations(index))
        .collect()
}
