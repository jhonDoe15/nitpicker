mod callers;
mod constants;
mod source;

use super::query::View;
use super::summary::Role;
use callers::Callers;
use serde_json::{Value, json};
use source::{Source, path_nodes};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

const PATH_TYPES: [&str; 3] = ["Path", "Paths", "File"];

pub fn fixed_paths(view: &View) -> Vec<Value> {
    let callers = Callers::new(view);
    let mut found = Vec::new();
    for path in candidates(view) {
        if !builds_paths(&path) {
            continue;
        }
        let Some(source) = callers.source(&path) else { continue };
        found.extend(
            settled(&callers, &source)
                .into_iter()
                .map(|line| json!({ "source": path, "line": line })),
        );
    }
    found
}

fn builds_paths(path: &str) -> bool {
    std::fs::read(path).is_ok_and(|bytes| {
        let text = String::from_utf8_lossy(&bytes);
        ["resolve(", "Path.of(", "Paths.get(", "File("]
            .iter()
            .any(|call| text.contains(call))
    })
}

fn candidates(view: &View) -> BTreeSet<String> {
    let names = &view.index.names;
    let words: Vec<_> = PATH_TYPES.iter().filter_map(|word| names.find(word)).collect();
    let mut found = BTreeSet::new();
    for (id, module) in &view.index.modules {
        if view.blind(id).is_some() {
            continue;
        }
        let shipped: BTreeSet<&Path> = module
            .types
            .iter()
            .filter(|found| found.role == Role::Main)
            .filter_map(|found| found.source.as_deref())
            .filter(|path| path.extension().is_some_and(|extension| extension == "java"))
            .collect();
        let mentioning = module.mentioned.keys().filter(|(word, _)| words.contains(word));
        found.extend(
            mentioning
                .map(|(_, file)| names.text(*file))
                .filter(|file| shipped.contains(Path::new(file)))
                .map(str::to_string),
        );
    }
    found
}

fn settled(callers: &Callers, source: &Source) -> Vec<usize> {
    let mut lines: BTreeMap<usize, bool> = BTreeMap::new();
    for (node, arguments) in path_nodes(source) {
        let Some(method) = source.method_around(node) else {
            lines.insert(source.line(node), false);
            continue;
        };
        let parameters = source.parameters(method);
        let used: BTreeSet<usize> = arguments
            .iter()
            .flat_map(|argument| source.identifiers(*argument))
            .filter_map(|name| {
                parameters
                    .iter()
                    .position(|parameter| *parameter == Some(source.text(name)))
            })
            .collect();
        if used.is_empty() {
            continue;
        }
        let fixed = fixed(callers, source, method, &used);
        lines
            .entry(source.line(node))
            .and_modify(|all| *all &= fixed)
            .or_insert(fixed);
    }
    lines
        .into_iter()
        .filter(|(_, fixed)| *fixed)
        .map(|(line, _)| line)
        .collect()
}

fn fixed(callers: &Callers, source: &Source, method: Node, used: &BTreeSet<usize>) -> bool {
    let Some(symbol) = callers.symbol(source, method) else {
        return false;
    };
    used.iter().all(|at| callers.fixed(symbol, *at))
}
