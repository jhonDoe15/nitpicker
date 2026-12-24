//! What each function leaves running: its own spawns and those of the functions it calls, taken to a fixed point.
//! Of two paths to one spawn the shortest is kept.
use super::Start;
use super::index::{Call, Function};
use std::collections::{BTreeMap, HashMap};

const LONGEST_PATH: usize = 8;

/// The starts of a function by spawn.
pub type Summary = BTreeMap<(usize, usize, &'static str), Start>;

fn add(summary: &mut Summary, start: Start) -> bool {
    let key = (start.site.0, start.site.1, start.via);
    let shorter = summary
        .get(&key)
        .is_none_or(|known| (start.path.len(), &start.path) < (known.path.len(), &known.path));
    if shorter {
        summary.insert(key, start);
    }
    shorter
}

/// What a call inherits from the function it names. An `async fn` runs only where it is awaited.
pub fn inherited(call: &Call, functions: &HashMap<&str, &Function>, known: &HashMap<&str, Summary>) -> Vec<Start> {
    let Some(target) = call.target.as_deref() else {
        return Vec::new();
    };
    let runs = functions
        .get(target)
        .is_some_and(|function| call.awaited || !function.asynchronous);
    let Some(summary) = known.get(target).filter(|_| runs) else {
        return Vec::new();
    };
    let through = |start: &Start| {
        let mut path: Vec<String> = std::iter::once(call.label.clone())
            .chain(start.path.iter().cloned())
            .collect();
        if path.len() > LONGEST_PATH {
            path.drain(LONGEST_PATH - 1..path.len() - 1);
        }
        Start { path, ..start.clone() }
    };
    summary.values().map(through).collect()
}

pub fn solve<'f>(functions: &HashMap<&'f str, &'f Function>) -> HashMap<&'f str, Summary> {
    let mut order: Vec<&str> = functions.keys().copied().collect();
    order.sort_unstable();
    let mut known: HashMap<&str, Summary> = HashMap::new();
    for path in &order {
        let summary = known.entry(path).or_default();
        for start in functions[path].calls.iter().filter_map(|call| call.direct.clone()) {
            add(summary, start);
        }
    }
    let mut changed = true;
    while changed {
        changed = false;
        for path in &order {
            let found: Vec<Start> = functions[path]
                .calls
                .iter()
                .flat_map(|call| inherited(call, functions, &known))
                .collect();
            let summary = known.entry(path).or_default();
            for start in found {
                changed |= add(summary, start);
            }
        }
    }
    known
}
