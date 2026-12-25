use super::methods::reach::Methods;
use super::methods::{Facts, Held, Method};
use super::outer::{Callers, excludes};
use super::takes::{Library, Take};
use super::{Files, finding};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use std::collections::{BTreeMap, BTreeSet};

const ID: &str = "no-opposite-lock-order";

#[derive(Default)]
pub struct OppositeLockOrder(pub Files);

struct Step<'f> {
    file: &'f str,
    held: &'f Held,
    method: &'f Method,
    outer: Vec<Take>,
    second: &'f Take,
    through: Option<(&'f str, &'f str)>,
    place: (usize, usize),
    waits: &'static str,
}

type Reached<'f> = (&'f Take, Option<(&'f str, &'f str)>, usize, (usize, usize));

type Key<'f> = (&'f std::path::Path, &'f str, &'f [String], &'f [String]);

impl FileRule for OppositeLockOrder {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        self.0.note(file);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.noted();
        let packages = Methods::by_package(&files);
        let callers = Callers::of(files.values().map(|facts| &**facts));
        let mut orders: BTreeMap<Key, Vec<Step>> = BTreeMap::new();
        for (file, facts) in &files {
            let Some(methods) = packages.get(facts.package.as_path()) else {
                continue;
            };
            for held in facts
                .held
                .iter()
                .filter(|held| !facts.one_thread && !callers.alone(facts, held))
            {
                for step in steps(file, facts, held, methods, &callers) {
                    let key = (
                        facts.package.as_path(),
                        held.holder.as_str(),
                        &*held.take.path,
                        &*step.second.path,
                    );
                    orders.entry(key).or_default().push(step);
                }
            }
        }
        for ((package, holder, first, second), steps) in &orders {
            let Some(others) = orders.get(&(*package, *holder, *second, *first)) else {
                continue;
            };
            let (here, there) = (methods(steps), methods(others));
            if here > there || here == there && first < second {
                continue;
            }
            let mut seen = BTreeSet::new();
            for step in steps {
                let Some(other) = others.iter().find(|other| step.can_block(other)) else {
                    continue;
                };
                if seen.insert(step.held.method.as_str()) {
                    out.push(finding(ID, step.file, step.place, message(step, other)));
                }
            }
        }
    }
}

impl Step<'_> {
    fn can_block(&self, other: &Step) -> bool {
        let apart = self
            .outer
            .iter()
            .any(|lock| other.outer.iter().any(|same| excludes(lock, same)));
        let (one, two) = (&self.method.cfg, &other.method.cfg);
        let together = one.is_empty() || two.is_empty() || one == two;
        together && excludes(&self.held.take, other.second) && excludes(self.second, &other.held.take) && !apart
    }
}

fn methods(steps: &[Step]) -> usize {
    steps
        .iter()
        .map(|step| step.held.method.as_str())
        .collect::<BTreeSet<_>>()
        .len()
}

fn steps<'f>(
    file: &'f str,
    facts: &'f Facts,
    held: &'f Held,
    methods: &Methods<'f>,
    callers: &Callers<'f>,
) -> Vec<Step<'f>> {
    let library = |take: &Take| methods.library(&held.holder, take);
    let Some(own) = library(&held.take).filter(|library| held.take.holds(*library)) else {
        return Vec::new();
    };
    let Some(method) = callers.method(facts, held).filter(|method| !method.starts) else {
        return Vec::new();
    };
    let direct = held
        .takes
        .iter()
        .map(|take| (take, None, take.at, (take.line, take.column)));
    let called = held.calls.iter().flat_map(|call| {
        let place = (call.line, call.column);
        let reached = methods.reached(call);
        let stuck = reached.iter().any(|(_, take)| take.clashes(&held.take, own));
        let steps = reached.into_iter().filter(move |_| !stuck);
        steps.map(move |(last, take)| (take, Some((call.name.as_str(), last)), call.at, place))
    });
    let step = |(second, through, at, place): Reached<'f>| {
        let library = library(second).filter(|library| second.waits(*library))?;
        let waits = if library == Library::Tokio { "tasks" } else { "threads" };
        let outer = callers.around(facts, held, at);
        let new = second.path != held.take.path && !outer.iter().any(|lock| excludes(lock, second));
        new.then_some(Step {
            file,
            held,
            method,
            outer,
            second,
            through,
            place,
            waits,
        })
    };
    direct.chain(called).filter_map(step).collect()
}

fn message(step: &Step, other: &Step) -> String {
    let (first, second) = (step.held.take.path.join("."), step.second.path.join("."));
    let does = match step.through {
        None => format!("This locks `self.{second}`"),
        Some((called, last)) if called == last => format!("`{called}` locks `self.{second}`"),
        Some((called, last)) => format!("`{called}` reaches `{last}`, which locks `self.{second}`"),
    };
    let place = if step.file == other.file {
        format!("line {}", other.place.0)
    } else {
        let name = other.file.rsplit(['/', '\\']).next().unwrap_or_default();
        format!("{name}, line {}", other.place.0)
    };
    let name = other.held.method.rsplit("::").next().unwrap_or_default();
    let same = step.held.method == other.held.method;
    let method = if same {
        "the same method".to_string()
    } else {
        format!("`{name}`")
    };
    let (waits, run) = (step.waits, if same { "it" } else { "both" });
    format!(
        "{does} while `self.{first}` is held, and {method} ({place}) locks them the other way round: \
         two {waits} that run {run} can wait for each other and never go on. \
         Take the two locks in the same order everywhere, or drop the first guard before the second lock."
    )
}
