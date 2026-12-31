//! The re-export graph over module facts, as `preset/unused-api/test-only/reexport-graph.mts` builds and walks it.
//! It reads and parses nothing: the caller hands it a module for each file.
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};

pub const EVERYTHING: &str = "<everything>";
pub const NAMED_EXPORTS: &str = "<named exports>";
const DEFAULT_EXPORT: &str = "default";

#[derive(Clone, Serialize)]
pub struct Named {
    pub exported: String,
    pub imported: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub namespace: bool,
    #[serde(rename = "viaImport", skip_serializing_if = "std::ops::Not::not")]
    pub via_import: bool,
}

/// An export that passes on another module's; `named` is `None` for `export * from`.
#[derive(Clone, Serialize)]
pub struct Link {
    #[serde(flatten)]
    pub named: Option<Named>,
    pub source: String,
}

#[derive(Clone, Serialize)]
pub struct Reference {
    pub source: String,
    pub imported: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<String>>,
}

#[derive(Default, Serialize)]
pub struct Module {
    pub edges: Vec<Link>,
    pub references: Vec<Reference>,
}

#[derive(Clone)]
pub struct Node {
    pub file: String,
    pub name: String,
    pub via_import: bool,
    pub members: Option<Vec<String>>,
}

pub struct Chain {
    pub host_file: String,
    pub host_name: Option<String>,
    pub node: Node,
}

/// A name in a file, the key of a set of used declarations.
pub type Declared = (String, String);

fn next_nodes(node: &Node, named: &Named, source: &str) -> Vec<Node> {
    let via_import = node.via_import || named.via_import;
    let step = |name: &str, members: Option<Vec<String>>| Node {
        file: source.to_string(),
        name: name.to_string(),
        via_import,
        members,
    };
    match &node.members {
        Some(members) if named.imported == EVERYTHING => members.iter().map(|name| step(name, None)).collect(),
        _ => vec![step(&named.imported, node.members.clone())],
    }
}

/// Whether the file declares the name itself, and where the walk goes from here.
fn expand(node: &Node, links: &[Link]) -> (bool, Vec<Node>) {
    let through = |link: &Link, name: &str| Node {
        file: link.source.clone(),
        name: name.to_string(),
        ..node.clone()
    };
    if node.name == EVERYTHING || node.name == NAMED_EXPORTS {
        let skips_default = node.name == NAMED_EXPORTS;
        let next = links.iter().flat_map(|link| match &link.named {
            Some(named) if skips_default && named.exported == DEFAULT_EXPORT => Vec::new(),
            Some(named) => next_nodes(node, named, &link.source),
            None => vec![Node {
                members: None,
                ..through(link, NAMED_EXPORTS)
            }],
        });
        return (true, next.collect());
    }
    let named: Vec<(&Named, &str)> = links
        .iter()
        .filter_map(|link| Some((link.named.as_ref()?, link.source.as_str())))
        .filter(|(named, _)| named.exported == node.name)
        .collect();
    if !named.is_empty() {
        let next = named
            .into_iter()
            .flat_map(|(named, source)| next_nodes(node, named, source));
        return (false, next.collect());
    }
    let stars = links
        .iter()
        .filter(|link| link.named.is_none() && node.name != DEFAULT_EXPORT);
    (true, stars.map(|link| through(link, &node.name)).collect())
}

pub fn is_covered(used: &HashSet<Declared>, file: &str, name: &str) -> bool {
    let has = |name: &str| used.contains(&(file.to_string(), name.to_string()));
    has(name) || has(EVERYTHING) || (name != DEFAULT_EXPORT && has(NAMED_EXPORTS))
}

pub struct Graph<'m, F: Fn(&str) -> &'m Module> {
    pub module_of: F,
}

impl<'m, F: Fn(&str) -> &'m Module> Graph<'m, F> {
    fn declarations_from(&self, start: Node) -> Vec<Node> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![start];
        let mut found = Vec::new();
        let mut index = 0;
        while index < pending.len() {
            let node = pending[index].clone();
            index += 1;
            let members = node.members.as_deref().unwrap_or_default().join(",");
            if !seen.insert((node.file.clone(), node.name.clone(), members)) {
                continue;
            }
            let (declares, next) = expand(&node, &(self.module_of)(&node.file).edges);
            if declares {
                found.push(node);
            }
            pending.extend(next);
        }
        found
    }

    fn declared(&self, start: Node) -> impl Iterator<Item = Declared> {
        let found = self.declarations_from(start);
        found.into_iter().map(|node| (node.file, node.name))
    }

    pub fn used_by<'r>(&self, references: impl IntoIterator<Item = &'r Reference>) -> HashSet<Declared> {
        let starts = references.into_iter().map(|reference| Node {
            file: reference.source.clone(),
            name: reference.imported.clone(),
            via_import: false,
            members: reference.members.clone(),
        });
        starts.flat_map(|start| self.declared(start)).collect()
    }

    pub fn surface_of<'f>(&self, files: impl IntoIterator<Item = &'f str>) -> HashSet<Declared> {
        let starts = files.into_iter().map(|file| Node {
            file: file.to_string(),
            name: EVERYTHING.to_string(),
            via_import: false,
            members: None,
        });
        starts.flat_map(|start| self.declared(start)).collect()
    }

    pub fn chains_of(&self, file: &str) -> Vec<Chain> {
        let edges = &(self.module_of)(file).edges;
        let chains = edges.iter().flat_map(|link| {
            let (from, name) = match &link.named {
                None => (link.source.as_str(), NAMED_EXPORTS),
                Some(named) => (file, named.exported.as_str()),
            };
            let host_name = link.named.as_ref().filter(|named| !named.namespace);
            let start = Node {
                file: from.to_string(),
                name: name.to_string(),
                via_import: false,
                members: None,
            };
            self.declarations_from(start).into_iter().map(move |node| Chain {
                host_file: file.to_string(),
                host_name: host_name.map(|named| named.exported.clone()),
                node,
            })
        });
        chains.collect()
    }
}
