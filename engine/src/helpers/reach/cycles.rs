use crate::helpers::Source;
use std::collections::{HashMap, HashSet};

pub struct Graph<'a> {
    edges: HashMap<&'a str, HashSet<&'a str>>,
}

fn java_node(source: &Source) -> &str {
    &source.space
}

impl<'a> Graph<'a> {
    pub fn new(language: &str, sources: &'a [Source]) -> Self {
        let mut edges: HashMap<&str, HashSet<&str>> = HashMap::new();
        match language {
            "typescript" => {
                for source in sources {
                    let targets = source.imports.iter().map(String::as_str);
                    edges.entry(&source.file).or_default().extend(targets);
                }
            }
            "java" => {
                let packages: HashSet<&str> = sources.iter().map(java_node).collect();
                for source in sources {
                    let imported = source
                        .imports
                        .iter()
                        .filter_map(|full| full.match_indices('.').rev().find_map(|(at, _)| packages.get(&full[..at])));
                    edges.entry(java_node(source)).or_default().extend(imported.copied());
                }
            }
            _ => {}
        }
        Graph { edges }
    }

    pub fn leads(&self, start: &str, goal: &str) -> bool {
        let mut pending = vec![start];
        let mut seen = HashSet::new();
        while let Some(node) = pending.pop() {
            for next in self.edges.get(node).into_iter().flatten() {
                if *next == goal {
                    return true;
                }
                if seen.insert(*next) {
                    pending.push(next);
                }
            }
        }
        false
    }

    pub fn unsure(&self, start: &str, sources: &HashMap<&str, &Source>) -> bool {
        let mut pending = vec![start];
        let mut seen = HashSet::new();
        while let Some(node) = pending.pop() {
            if sources.get(node).is_none_or(|source| source.unresolved) {
                return true;
            }
            for next in self.edges.get(node).into_iter().flatten() {
                if seen.insert(*next) {
                    pending.push(next);
                }
            }
        }
        false
    }
}
