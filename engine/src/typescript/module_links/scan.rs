//! What the test-only export scan asks of the graph about a whole project, as `reexportScan` and `survivors` in
//! `preset/unused-api/test-only/reexported-exports.mts` do: the re-export chains of the entry files whose end the
//! support files use, and which declarations of the files at those ends the support files, the public files and the
//! production files reach.
use super::graph::{Declared, Graph, Module, Reference, is_covered};
use crate::typescript::structure::reuse::modules::{EVERYTHING, NAMED_EXPORTS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Deserialize)]
pub struct Asked {
    pub entries: Vec<String>,
    pub support: Vec<String>,
    pub public: Vec<String>,
    pub production: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chain {
    pub host_file: String,
    pub host_name: Option<String>,
    pub file: String,
    pub name: String,
    pub via_import: bool,
}

#[derive(Default, Serialize)]
pub struct Answer {
    /// Whether the entry files pass anything on; without that nothing else is asked.
    pub reexported: bool,
    pub chains: Vec<Chain>,
    pub tested: BTreeSet<Declared>,
    pub surface: BTreeSet<Declared>,
    pub production: BTreeSet<Declared>,
}

/// The imports of a support file use what they name, and what it passes on it uses too.
fn uses(module: &Module) -> impl Iterator<Item = Reference> {
    let passed = module.edges.iter().map(|link| Reference {
        source: link.source.clone(),
        imported: link
            .named
            .as_ref()
            .map_or_else(|| NAMED_EXPORTS.to_string(), |named| named.imported.clone()),
        members: None,
    });
    module.references.iter().cloned().chain(passed)
}

impl Asked {
    pub fn answer(&self, modules: &BTreeMap<&str, Module>) -> Answer {
        let none = Module::default();
        let graph = Graph {
            module_of: |file: &str| modules.get(file).unwrap_or(&none),
        };
        let module = |file: &String| modules.get(file.as_str()).unwrap_or(&none);
        let chains: Vec<_> = self.entries.iter().flat_map(|file| graph.chains_of(file)).collect();
        if chains.is_empty() {
            return Answer::default();
        }
        let nothing = || Answer {
            reexported: true,
            ..Answer::default()
        };
        let support: Vec<Reference> = self.support.iter().flat_map(|file| uses(module(file))).collect();
        let tested = graph.used_by(&support);
        let touched: HashSet<&str> = tested.iter().map(|(file, _)| file.as_str()).collect();
        let chains: Vec<Chain> = chains
            .into_iter()
            .filter(|chain| {
                let node = &chain.node;
                match node.name == EVERYTHING || node.name == NAMED_EXPORTS {
                    true => touched.contains(node.file.as_str()),
                    false => is_covered(&tested, &node.file, &node.name),
                }
            })
            .map(|chain| Chain {
                host_file: chain.host_file,
                host_name: chain.host_name,
                file: chain.node.file,
                name: chain.node.name,
                via_import: chain.node.via_import,
            })
            .collect();
        if chains.is_empty() {
            return nothing();
        }
        let ends: HashSet<&str> = chains.iter().map(|chain| chain.file.as_str()).collect();
        let at_ends = |used: &HashSet<Declared>| {
            let kept = used.iter().filter(|(file, _)| ends.contains(file.as_str()));
            kept.cloned().collect::<BTreeSet<_>>()
        };
        let production = self.production.iter().flat_map(|file| &module(file).references);
        Answer {
            reexported: true,
            tested: at_ends(&tested),
            surface: at_ends(&graph.surface_of(self.public.iter().map(String::as_str))),
            production: at_ends(&graph.used_by(production)),
            chains,
        }
    }
}
