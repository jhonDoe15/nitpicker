//! What the files of a run hand between methods: which parameters reach a sink, and the calls that wait to know it.
use crate::engine::finding::Finding;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Method {
    pub class: String,
    pub name: String,
    pub arity: usize,
}

/// Where a value is handed: a `java.sql` call, or a parameter of a method of the run.
#[derive(Clone)]
pub enum Target {
    Known(&'static str),
    Passed(Method, usize),
}

struct Waiting {
    method: (String, String),
    target: Target,
    priority: u8,
    /// The finding as each pattern would give it.
    found: [Option<Finding>; 2],
}

#[derive(Default)]
struct Held {
    passes: Vec<((Method, usize), Target)>,
    waiting: Vec<Waiting>,
}

#[derive(Default)]
pub struct Passed(Mutex<Held>);

/// What the run keeps until every file is read.
#[derive(Default)]
pub struct Handed {
    pub(super) sql: Passed,
    pub(super) files: Files,
}

impl Handed {
    pub fn settle(&self, out: &mut Vec<Finding>) {
        self.sql.settle(out);
        self.files.settle(out);
    }
}

#[derive(Default)]
struct Paths {
    passes: Vec<((Method, usize), (Method, usize))>,
    sinks: HashSet<(Method, usize)>,
    waiting: Vec<((Method, usize), Finding)>,
}

/// The parameters that name a file to open, and the calls that hand one a request value.
#[derive(Default)]
pub struct Files(Mutex<Paths>);

impl Files {
    pub(super) fn sink(&self, parameter: (Method, usize)) {
        if let Ok(mut held) = self.0.lock() {
            held.sinks.insert(parameter);
        }
    }

    pub(super) fn pass(&self, from: (Method, usize), to: (Method, usize)) {
        if let Ok(mut held) = self.0.lock() {
            held.passes.push((from, to));
        }
    }

    pub(super) fn wait(&self, parameter: (Method, usize), found: Finding) {
        if let Ok(mut held) = self.0.lock() {
            held.waiting.push((parameter, found));
        }
    }

    fn settle(&self, out: &mut Vec<Finding>) {
        let Ok(mut held) = self.0.lock() else {
            return;
        };
        let mut held = std::mem::take(&mut *held);
        loop {
            let before = held.sinks.len();
            for (from, to) in &held.passes {
                if held.sinks.contains(to) {
                    held.sinks.insert(from.clone());
                }
            }
            if held.sinks.len() == before {
                break;
            }
        }
        let sinks = held.sinks;
        out.extend(
            held.waiting
                .into_iter()
                .filter(|(parameter, _)| sinks.contains(parameter))
                .map(|(_, found)| found),
        );
    }
}

impl Passed {
    pub(super) fn pass(&self, from: (Method, usize), to: Target) {
        if let Ok(mut held) = self.0.lock() {
            held.passes.push((from, to));
        }
    }

    pub(super) fn note(&self, method: (String, String), target: Target, priority: u8, found: [Option<Finding>; 2]) {
        if let Ok(mut held) = self.0.lock() {
            held.waiting.push(Waiting {
                method,
                target,
                priority,
                found,
            });
        }
    }

    /// The findings of the run: one for each pattern and priority of a method, at its first call.
    pub fn settle(&self, out: &mut Vec<Finding>) {
        let Ok(mut held) = self.0.lock() else {
            return;
        };
        let held = std::mem::take(&mut *held);
        let mut sinks: HashMap<(Method, usize), &'static str> = HashMap::new();
        let pattern_of = |sinks: &HashMap<(Method, usize), &'static str>, target: &Target| match target {
            Target::Known(pattern) => Some(*pattern),
            Target::Passed(method, at) => sinks.get(&(method.clone(), *at)).copied(),
        };
        loop {
            let before = sinks.len();
            for (from, to) in &held.passes {
                if let Some(pattern) = pattern_of(&sinks, to) {
                    sinks.entry(from.clone()).or_insert(pattern);
                }
            }
            if sinks.len() == before {
                break;
            }
        }
        let mut waiting = held.waiting;
        waiting.sort_by_key(|one| one.found.iter().flatten().map(|finding| finding.line).next());
        let mut methods: HashMap<((String, String), &'static str), Vec<(u8, Finding)>> = HashMap::new();
        for one in waiting {
            let Some(pattern) = pattern_of(&sinks, &one.target) else {
                continue;
            };
            let [execute, prepare] = one.found;
            if let Some(found) = if pattern == super::sql::EXECUTE {
                execute
            } else {
                prepare
            } {
                methods
                    .entry((one.method, pattern))
                    .or_default()
                    .push((one.priority, found));
            }
        }
        out.extend(methods.into_values().flat_map(chosen));
    }
}

/// What `SpotBugs` keeps of a method's calls, in code order: the first of the best priority when that is 1 or 2, and
/// the first of priority 3 when it comes before every other one.
fn chosen(calls: Vec<(u8, Finding)>) -> Vec<Finding> {
    let best = calls.iter().map(|(priority, _)| *priority).min().unwrap_or(3);
    let mut low = calls.first().is_some_and(|(priority, _)| *priority == 3);
    let mut high = best < 3;
    calls
        .into_iter()
        .filter_map(|(priority, found)| {
            let keep = if priority == 3 {
                std::mem::take(&mut low)
            } else {
                priority == best && std::mem::take(&mut high)
            };
            keep.then_some(found)
        })
        .collect()
}
