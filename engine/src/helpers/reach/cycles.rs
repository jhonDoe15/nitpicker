use crate::helpers::Source;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

pub struct Graph<'a> {
    edges: HashMap<&'a str, HashSet<&'a str>>,
    known: HashSet<&'a str>,
    loose: HashSet<&'a str>,
    ids: HashMap<&'a str, usize>,
    names: Vec<&'a str>,
    next: Vec<Vec<usize>>,
    reached: Vec<OnceLock<Reached>>,
}

struct Reached {
    nodes: Vec<u64>,
    doubted: bool,
}

fn java_node(source: &Source) -> &str {
    &source.space
}

fn named<'a>(source: &Source, packages: &HashSet<&'a str>, lengths: &BTreeSet<usize>) -> HashSet<&'a str> {
    let mut found = HashSet::new();
    let text = source.text.as_str();
    let starts = |rest: &str| rest.starts_with(|letter: char| letter.is_uppercase() || letter == '*');
    for (at, _) in text.match_indices('.').filter(|(at, _)| starts(&text[at + 1..])) {
        let spelled = lengths.iter().take_while(|length| **length <= at);
        let written = spelled.filter_map(|length| text.get(at - length..at));
        found.extend(
            written
                .filter_map(|one| packages.get(one))
                .filter(|one| **one != source.space),
        );
    }
    found
}

/// What each file imports, or for Java each package.
fn edges<'a>(language: &str, sources: &'a [Source]) -> HashMap<&'a str, HashSet<&'a str>> {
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
            let lengths: BTreeSet<usize> = packages.iter().map(|one| one.len()).filter(|one| *one > 0).collect();
            for source in sources {
                let targets = java_targets(source, &packages);
                let spelled = named(source, &packages, &lengths);
                edges
                    .entry(java_node(source))
                    .or_default()
                    .extend(targets.chain(spelled));
            }
        }
        _ => {}
    }
    edges
}

/// The listed package of each import of a Java file.
fn java_targets<'a>(source: &'a Source, packages: &HashSet<&'a str>) -> impl Iterator<Item = &'a str> {
    source.imports.iter().filter_map(|full| {
        let mut dots = full.match_indices('.').rev();
        dots.find_map(|(at, _)| packages.get(&full[..at]).copied())
    })
}

impl<'a> Graph<'a> {
    pub fn new(language: &str, sources: &'a [Source]) -> Self {
        let edges = edges(language, sources);
        let node = |source: &'a Source| {
            if language == "java" {
                java_node(source)
            } else {
                source.file.as_str()
            }
        };
        let known = sources.iter().map(node).collect();
        let loose = sources.iter().filter(|source| source.unresolved).map(node).collect();
        let mut ids: HashMap<&str, usize> = HashMap::new();
        for node in edges
            .iter()
            .flat_map(|(node, next)| std::iter::once(*node).chain(next.iter().copied()))
        {
            let at = ids.len();
            ids.entry(node).or_insert(at);
        }
        let mut names = vec![""; ids.len()];
        for (name, id) in &ids {
            names[*id] = name;
        }
        let mut next = vec![Vec::new(); ids.len()];
        for (node, targets) in &edges {
            next[ids[node]] = targets.iter().map(|target| ids[target]).collect();
        }
        let reached = std::iter::repeat_with(OnceLock::new).take(ids.len()).collect();
        Graph {
            edges,
            known,
            loose,
            ids,
            names,
            next,
            reached,
        }
    }

    fn doubted(&self, node: &str) -> bool {
        !self.known.contains(node) || self.loose.contains(node)
    }

    fn reached(&self, start: usize) -> Reached {
        let mut nodes = vec![0u64; self.ids.len().div_ceil(64)];
        let mut doubted = false;
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            for &next in &self.next[node] {
                let (word, bit) = (next / 64, 1u64 << (next % 64));
                if nodes[word] & bit == 0 {
                    nodes[word] |= bit;
                    doubted |= self.doubted(self.names[next]);
                    pending.push(next);
                }
            }
        }
        Reached { nodes, doubted }
    }

    fn from(&self, start: &str) -> Option<&Reached> {
        let &at = self.ids.get(start)?;
        Some(self.reached[at].get_or_init(|| self.reached(at)))
    }

    pub fn leads(&self, start: &str, goal: &str) -> bool {
        let Some(&goal) = self.ids.get(goal) else {
            return false;
        };
        self.from(start)
            .is_some_and(|reached| reached.nodes[goal / 64] & (1u64 << (goal % 64)) != 0)
    }

    pub fn crosses(&self, from: &dyn Fn(&str) -> bool, into: &dyn Fn(&str) -> bool) -> bool {
        self.edges
            .iter()
            .filter(|(node, _)| from(node))
            .any(|(_, next)| next.iter().any(|node| into(node)))
    }

    pub fn unsure(&self, start: &str) -> bool {
        self.doubted(start) || self.from(start).is_some_and(|reached| reached.doubted)
    }
}
