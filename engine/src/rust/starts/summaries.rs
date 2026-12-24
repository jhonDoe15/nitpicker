//! What each function leaves running: its own spawns and those of the functions it calls, taken to a fixed point.
//! Of two paths to one spawn the shortest is kept.
use super::Start;
use super::index::{Call, Function};
use std::collections::{BTreeMap, HashMap};

const LONGEST_PATH: usize = 8;

/// The functions of each path: more than one under `cfg`, or for the impls of one trait on one type.
pub type Definitions<'f> = HashMap<&'f str, Vec<&'f Function>>;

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
pub fn inherited(call: &Call, functions: &Definitions, known: &HashMap<&str, Summary>) -> Vec<Start> {
    let Some(target) = call.target.as_deref() else {
        return Vec::new();
    };
    let runs = functions
        .get(target)
        .is_some_and(|defined| call.awaited || defined.iter().all(|function| !function.asynchronous));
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

fn made(function: &Function, functions: &Definitions, known: &HashMap<&str, Summary>) -> Vec<Start> {
    let through = |call: &Call| {
        let direct = call.direct.clone().into_iter();
        direct.chain(inherited(call, functions, known)).collect::<Vec<_>>()
    };
    function.calls.iter().flat_map(through).collect()
}

/// Which definition a call means is not known, so only a kind of work that every one of them starts counts.
pub fn solve<'f>(functions: &Definitions<'f>) -> HashMap<&'f str, Summary> {
    let mut order: Vec<&str> = functions.keys().copied().collect();
    order.sort_unstable();
    let mut known: HashMap<&str, Summary> = HashMap::new();
    let mut changed = true;
    while changed {
        changed = false;
        for path in &order {
            let each: Vec<Vec<Start>> = functions[path]
                .iter()
                .map(|function| made(function, functions, &known))
                .collect();
            let shared = |via| each.iter().all(|starts| starts.iter().any(|start| start.via == via));
            let found: Vec<Start> = each
                .iter()
                .flatten()
                .filter(|start| shared(start.via))
                .cloned()
                .collect();
            let summary = known.entry(path).or_default();
            for start in found {
                changed |= add(summary, start);
            }
        }
    }
    known
}
