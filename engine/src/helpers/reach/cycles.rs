use crate::helpers::Source;
use std::collections::{HashMap, HashSet};

pub struct Graph<'a> {
    edges: HashMap<&'a str, HashSet<&'a str>>,
    known: HashSet<&'a str>,
    loose: HashSet<&'a str>,
}

fn java_node(source: &Source) -> &str {
    &source.space
}

fn named(source: &Source, package: &str) -> bool {
    if package.is_empty() || package == source.space {
        return false;
    }
    let spelled = format!("{package}.");
    let starts = |rest: &str| rest.starts_with(|letter: char| letter.is_uppercase() || letter == '*');
    source.text.match_indices(&spelled).any(|(at, _)| starts(&source.text[at + spelled.len()..]))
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
                    let spelled = packages.iter().filter(|package| named(source, package));
                    edges.entry(java_node(source)).or_default().extend(imported.chain(spelled).copied());
                }
            }
            _ => {}
        }
        let node = |source: &'a Source| if language == "java" { java_node(source) } else { source.file.as_str() };
        let known = sources.iter().map(node).collect();
        let loose = sources.iter().filter(|source| source.unresolved).map(node).collect();
        Graph { edges, known, loose }
    }

    fn walk(&self, start: &str, stop: &dyn Fn(&str) -> bool) -> bool {
        let mut pending = vec![start];
        let mut seen = HashSet::new();
        while let Some(node) = pending.pop() {
            for next in self.edges.get(node).into_iter().flatten() {
                if stop(next) {
                    return true;
                }
                if seen.insert(*next) {
                    pending.push(next);
                }
            }
        }
        false
    }

    pub fn leads(&self, start: &str, goal: &str) -> bool {
        self.walk(start, &|next| next == goal)
    }

    pub fn crosses(&self, from: &dyn Fn(&str) -> bool, into: &dyn Fn(&str) -> bool) -> bool {
        self.edges.iter().filter(|(node, _)| from(node)).any(|(_, next)| next.iter().any(|node| into(node)))
    }

    pub fn unsure(&self, start: &str) -> bool {
        let doubted = |node: &str| !self.known.contains(node) || self.loose.contains(node);
        doubted(start) || self.walk(start, &doubted)
    }
}
