mod inputs;
mod probe;

use super::changes::Changes;
use inputs::{Change, Inputs, Kind, touches};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Deserialize)]
pub struct Request {
    analyzers: Vec<Analyzer>,
    #[serde(default)]
    roots: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Analyzer {
    name: String,
    #[serde(default)]
    inputs: Option<Inputs>,
    #[serde(default)]
    custom: bool,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    colocated_with: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub skipped: Vec<String>,
    pub affected: Vec<String>,
}

fn changed<'a>(changes: &'a Changes) -> Vec<Change<'a>> {
    let moved: HashSet<&str> = changes
        .renames
        .iter()
        .flat_map(|(from, to)| [from.as_str(), to.as_str()])
        .collect();
    let added: HashSet<&str> = changes.added.iter().map(String::as_str).collect();
    let deleted: HashSet<&str> = changes.deleted.iter().map(String::as_str).collect();
    let change = |path: &'a str| {
        let kind = match () {
            () if deleted.contains(path) || moved.contains(path) => Kind::Removed,
            () if added.contains(path) => Kind::Added,
            () => Kind::Modified,
        };
        Change { path, kind }
    };
    changes.touched.iter().map(String::as_str).map(change).collect()
}

fn require(analyzers: &[Analyzer], affected: &mut HashSet<String>) {
    let by_name: HashMap<&str, &Analyzer> = analyzers.iter().map(|one| (one.name.as_str(), one)).collect();
    let mut pending: Vec<String> = affected.iter().cloned().collect();
    while let Some(name) = pending.pop() {
        let Some(analyzer) = by_name.get(name.as_str()) else {
            continue;
        };
        for needed in analyzer.dependencies.iter().chain(&analyzer.colocated_with) {
            if by_name.contains_key(needed.as_str()) && affected.insert(needed.clone()) {
                pending.push(needed.clone());
            }
        }
    }
}

pub fn plan(root: &Path, commits: (&str, &str), changes: &Changes, request: &Request) -> Plan {
    let files = changed(changes);
    let mut read = HashMap::new();
    let mut reads = |change: &Change| {
        *read
            .entry(change.path.to_string())
            .or_insert_with(|| probe::reads_content(root, commits, change))
    };
    let mut affected = HashSet::new();
    for analyzer in &request.analyzers {
        let touched = analyzer.custom
            || files
                .iter()
                .any(|change| touches(analyzer.inputs.as_ref(), change, &request.roots, &mut reads));
        if touched {
            affected.insert(analyzer.name.clone());
        }
    }
    require(&request.analyzers, &mut affected);
    let names = |wanted: bool| {
        let of = request
            .analyzers
            .iter()
            .filter(|one| affected.contains(&one.name) == wanted);
        of.map(|one| one.name.clone()).collect()
    };
    Plan {
        skipped: names(false),
        affected: names(true),
    }
}
