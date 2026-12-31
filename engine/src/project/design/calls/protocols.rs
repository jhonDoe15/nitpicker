//! `caller-protocol`: the same steps on one value, repeated by its callers.
use super::{Received, received};
use crate::project::design::facts::{Call, Callable, Type, TypeKind};
use crate::project::design::index::{Index, by_place, grouped, listed};
use crate::project::rows::Row;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Reverse;

pub const RULE: &str = "caller-protocol";
const LEAST_STEPS: usize = 3;
const MOST_STEPS: usize = 8;
const LEAST_CALLERS: usize = 3;
const LEAST_MODULES: usize = 2;

struct Protocol<'f> {
    owner: &'f Type,
    steps: Vec<&'f str>,
    callers: Vec<&'f Callable>,
}

/// The run each call belongs to: calls that are statements of one list and directly follow each other.
fn runs(calls: &[Call]) -> Vec<Option<&str>> {
    let mut last: FxHashMap<(Option<&str>, &str), (usize, &str)> = FxHashMap::default();
    (calls.iter())
        .map(|call| {
            if call.run.is_some() {
                return call.run.as_deref();
            }
            let statement = call.statement.as_deref()?;
            let (list, at) = statement.split_once(':')?;
            let at: usize = at.parse().ok()?;
            let before = last.get(&(call.receiver.as_deref(), list));
            let run = before
                .filter(|(place, _)| place + 1 == at)
                .map_or(statement, |(_, run)| run);
            last.insert((call.receiver.as_deref(), list), (at, run));
            Some(run)
        })
        .collect()
}

fn is_setter(name: &str) -> bool {
    let rest = name.strip_prefix("set").or_else(|| name.strip_prefix("Set"));
    rest.is_some_and(|rest| rest.starts_with(|next: char| next.is_ascii_uppercase() || next == '_'))
}

/// The steps on one value that directly follow each other.
fn step_runs<'f>(callable: &'f Callable, index: &Index<'f>) -> Vec<Vec<Received<'f>>> {
    let runs = runs(&callable.calls);
    let calls = (received(callable, index).into_iter())
        .filter_map(|(at, found)| Some(((found.receiver, found.owner.id.as_str(), runs[at]?), found)));
    grouped(calls)
}

/// Every stretch of the steps that has enough different ones.
fn stretches<'f>(steps: &[&'f str]) -> Vec<Vec<&'f str>> {
    let mut kept = steps.to_vec();
    kept.dedup();
    kept.truncate(MOST_STEPS);
    let is_long = |found: &&[&str]| found.iter().collect::<FxHashSet<_>>().len() >= LEAST_STEPS;
    (0..kept.len())
        .flat_map(|from| (from..kept.len()).map(move |to| (from, to)))
        .map(|(from, to)| &kept[from..=to])
        .filter(is_long)
        .map(<[&str]>::to_vec)
        .collect()
}

fn sequences<'f>(callable: &'f Callable, index: &Index<'f>) -> Vec<(&'f Type, Vec<&'f str>)> {
    let mut found = Vec::new();
    for run in step_runs(callable, index) {
        let owner = run[0].owner;
        let is_judged = matches!(owner.kind, TypeKind::Class | TypeKind::Interface)
            && owner.file != callable.file
            && !owner.published;
        let steps: Vec<&Received> = (run.iter())
            .filter(|step| step.call.statement.is_none() || !is_setter(&step.member.name))
            .collect();
        let is_chain = (steps.iter()).any(|step| step.member.returns.as_ref() == Some(&owner.id));
        if is_judged && !is_chain {
            let names: Vec<&str> = steps.iter().map(|step| step.member.name.as_str()).collect();
            found.extend(stretches(&names).into_iter().map(|steps| (owner, steps)));
        }
    }
    found
}

fn protocols<'f>(index: &Index<'f>) -> Vec<Protocol<'f>> {
    let found = (index.callables.iter().copied()).flat_map(|callable| {
        let sequences = sequences(callable, index).into_iter();
        sequences.map(move |(owner, steps)| ((owner.id.as_str(), steps.clone()), (owner, steps, callable)))
    });
    let protocol = |mut group: Vec<(&'f Type, Vec<&'f str>, &'f Callable)>| {
        let mut seen = FxHashSet::default();
        let callers = (group.iter().map(|(_, _, callable)| *callable))
            .filter(|callable| seen.insert(callable.id.as_str()))
            .collect();
        let (owner, steps, _) = group.swap_remove(0);
        Protocol { owner, steps, callers }
    };
    grouped(found).into_iter().map(protocol).collect()
}

fn is_subsequence(shorter: &[&str], longer: &[&str]) -> bool {
    let mut rest = longer.iter();
    shorter.iter().all(|step| rest.any(|other| other == step))
}

fn covers(wider: &Protocol, other: &Protocol) -> bool {
    wider.owner.id == other.owner.id
        && is_subsequence(&other.steps, &wider.steps)
        && (other.callers.iter()).all(|caller| wider.callers.iter().any(|known| known.id == caller.id))
}

fn row(mut protocol: Protocol, index: &Index) -> Row {
    (protocol.callers).sort_by(|left, right| by_place((&left.file, left.line), (&right.file, right.line)));
    let Protocol { owner, steps, callers } = protocol;
    let sites: Vec<String> = callers.iter().map(|callable| index.site(callable)).collect();
    let message = format!(
        "{} callers repeat the same steps on {name}: {} ({}). Give {name} one operation that does these steps, so \
         callers cannot get the order or the cleanup wrong.",
        sites.len(),
        steps.join(" -> "),
        listed(&sites),
        name = owner.name,
    );
    Row::enforceable(RULE, &owner.file, format!("{}|{}", owner.id, steps.join(">")), message).line(owner.line)
}

pub fn repeated(index: &Index) -> Vec<Row> {
    let modules = |callers: &[&Callable]| {
        let files: FxHashSet<&str> = callers.iter().map(|callable| callable.file.as_str()).collect();
        files.len()
    };
    let mut candidates: Vec<Protocol> = protocols(index);
    candidates.retain(|found| found.callers.len() >= LEAST_CALLERS && modules(&found.callers) >= LEAST_MODULES);
    candidates.sort_by_key(|found| Reverse((found.steps.len(), found.callers.len())));
    let mut accepted: Vec<Protocol> = Vec::new();
    for candidate in candidates {
        if !accepted.iter().any(|wider| covers(wider, &candidate)) {
            accepted.push(candidate);
        }
    }
    accepted.into_iter().map(|protocol| row(protocol, index)).collect()
}
