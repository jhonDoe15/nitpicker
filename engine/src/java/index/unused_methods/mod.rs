use super::query::View;
use super::summary::{Role, Symbol};
use candidates::{Candidate, candidate, is_open_to_judgement};
use serde_json::{Value, json};
use sources::Sources;
use std::collections::{HashMap, HashSet};
use uses::{handed_on, modules_in_use};

pub(super) mod candidates;
mod circles;
mod compiled;
pub(super) mod framework;
pub(super) mod place;
pub(super) mod signature;
mod sources;
pub(super) mod uses;
mod written;

const RULE: &str = "coupling/unused-method";

pub fn unused_methods(view: &View) -> Vec<Value> {
    if !view.whole() {
        return Vec::new();
    }
    let candidates = candidates(view);
    let circles = circles::uncalled_circles(&callers(&candidates));
    let names: HashSet<&str> = circles
        .iter()
        .flatten()
        .map(|at| candidates[*at].signature.name)
        .collect();
    let mut sources = Sources::of(view, names);
    let mut rows: Vec<Value> = circles
        .iter()
        .flat_map(|circle| rows(view, &mut sources, &candidates, circle))
        .collect();
    rows.sort_by_cached_key(Value::to_string);
    rows
}

fn candidates<'a>(view: &View<'a>) -> Vec<Candidate<'a>> {
    let handed = handed_on(view);
    let in_use = modules_in_use(view);
    let mut found = Vec::new();
    for (id, module) in &view.index.modules {
        let is_support = !in_use.contains(id.as_str());
        for owner in module
            .types
            .iter()
            .filter(|owner| owner.role == Role::Main && owner.source.is_some())
        {
            if is_open_to_judgement(view, owner, &handed) {
                let unused = owner.members.iter().filter_map(|member| candidate(view, owner, member));
                found.extend(unused.filter(|found| !(is_support && found.tested_from.iter().any(|from| from != id))));
            }
        }
    }
    found
}

fn callers(candidates: &[Candidate]) -> Vec<Option<Vec<usize>>> {
    let names = |(at, candidate): (usize, &Candidate)| -> Vec<(Symbol, usize)> {
        candidate.called_from.iter().map(|name| (*name, at)).collect()
    };
    let known: HashMap<Symbol, usize> = candidates.iter().enumerate().flat_map(names).collect();
    candidates
        .iter()
        .map(|candidate| candidate.callers.iter().map(|from| known.get(from).copied()).collect())
        .collect()
}

fn rows(view: &View, sources: &mut Sources, candidates: &[Candidate], circle: &[usize]) -> Vec<Value> {
    let methods: Vec<&Candidate> = circle.iter().map(|at| &candidates[*at]).collect();
    let is_tested = methods.iter().any(|method| !method.tested_from.is_empty());
    let lines: Option<Vec<usize>> = methods
        .iter()
        .map(|method| sources.unused_at(view, method, is_tested))
        .collect();
    let shown = |method: &Candidate| {
        format!(
            "{}#{}",
            view.index.names.text(method.owner.name).replace('/', "."),
            method.signature.shown()
        )
    };
    let circle = methods
        .first()
        .filter(|_| methods.len() > 1)
        .map(|method| shown(method));
    let row = |(method, line): (&&Candidate, usize)| {
        let calls = |other: &&&Candidate| other.called_from.iter().any(|name| method.callers.contains(name));
        let others = methods.iter().filter(calls);
        let others: Vec<String> = others
            .filter(|other| !std::ptr::eq(**other, *method))
            .map(|other| shown(other))
            .collect();
        let callers = match &others[..] {
            _ if is_tested => "only tests call it".to_string(),
            [] if method.callers.is_empty() => "nothing in the build calls it".to_string(),
            [] => "only its own recursion calls it".to_string(),
            others => format!(
                "only {} calls it, and nothing outside this circle does",
                others.join(" and ")
            ),
        };
        let mut row = json!({
            "rule": RULE,
            "source": method.owner.source,
            "line": line,
            "symbol": shown(method),
            "values": { "callers": callers },
        });
        if let Some(circle) = &circle {
            row["circle"] = json!(circle);
        }
        row
    };
    let reported = |(method, _): &(&&Candidate, usize)| !method.is_private;
    lines.map_or_else(Vec::new, |lines| {
        methods.iter().zip(lines).filter(reported).map(row).collect()
    })
}
