//! What a module passes on and what it uses, from its imports, exports and reads, as `moduleLinks` in
//! `preset/unused-api/test-only/reexport-graph.mts` says it.
use super::Facts;
use super::graph::{Link, Module, Named, Reference};
use crate::typescript::structure::reuse::modules::{DEFAULT_EXPORT, EVERYTHING, Import, LocalExport};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
struct Binding<'a> {
    specifier: &'a str,
    imported: &'a str,
}

fn bindings(imports: &[Import]) -> HashMap<&str, Binding<'_>> {
    let mut found = HashMap::new();
    for import in imports {
        let specifier = import.specifier.as_str();
        let defaults = import.default_name.iter().map(|name| (name, DEFAULT_EXPORT));
        let namespaces = import.namespace_name.iter().map(|name| (name, EVERYTHING));
        let named = import.named.iter().map(|named| (&named.local, named.imported.as_str()));
        for (local, imported) in defaults.chain(namespaces).chain(named) {
            found.insert(local.as_str(), Binding { specifier, imported });
        }
    }
    found
}

/// The names that are read, and the names these are other names for.
fn used_names<'a>(aliases: &'a [LocalExport], referenced: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
    let mut used: HashSet<&str> = referenced.collect();
    let mut pending: Vec<&str> = used.iter().copied().collect();
    while let Some(name) = pending.pop() {
        for alias in aliases.iter().filter(|alias| alias.exported == name) {
            if used.insert(&alias.local) {
                pending.push(&alias.local);
            }
        }
    }
    used
}

fn root_of<'a>(name: &'a str, local_of: &HashMap<&'a str, &'a str>) -> &'a str {
    let mut seen = HashSet::from([name]);
    let mut current = name;
    while let Some(local) = local_of.get(current) {
        if !seen.insert(local) {
            break;
        }
        current = local;
    }
    current
}

pub fn module(facts: &Facts) -> Module {
    let exports = &facts.exports;
    let bound = bindings(&facts.imports);
    let used = used_names(&exports.aliases, facts.members.keys().map(String::as_str));
    let source = |specifier: &str| facts.sources.get(specifier).cloned();
    let link = |specifier: &str, named| {
        Some(Link {
            named,
            source: source(specifier)?,
        })
    };
    let mut edges = Vec::new();
    for reexport in &exports.reexports {
        if reexport.star {
            edges.extend(link(&reexport.specifier, None));
        }
        edges.extend(reexport.names.iter().filter_map(|name| {
            let named = Named {
                exported: name.exported.clone(),
                imported: name.imported.clone(),
                namespace: false,
                via_import: false,
            };
            link(&reexport.specifier, Some(named))
        }));
    }
    edges.extend(exports.namespaces.iter().filter_map(|namespace| {
        let named = Named {
            exported: namespace.name.clone(),
            imported: EVERYTHING.to_string(),
            namespace: true,
            via_import: false,
        };
        link(&namespace.specifier, Some(named))
    }));
    let local_of: HashMap<&str, &str> = exports
        .aliases
        .iter()
        .rev()
        .map(|alias| (alias.exported.as_str(), alias.local.as_str()))
        .collect();
    let passed = exports.locals.iter().chain(&exports.aliases);
    edges.extend(passed.clone().filter_map(|export| {
        let root = root_of(&export.local, &local_of);
        let binding = bound.get(root).filter(|_| !used.contains(root))?;
        let named = Named {
            exported: export.exported.clone(),
            imported: binding.imported.to_string(),
            namespace: false,
            via_import: true,
        };
        link(binding.specifier, Some(named))
    }));
    let escaping: HashSet<&str> = passed.map(|export| export.local.as_str()).collect();
    let read = bound
        .iter()
        .filter(|(local, _)| used.contains(*local))
        .filter_map(|(local, binding)| {
            let whole = escaping.contains(local) || binding.imported == EVERYTHING;
            Some(Reference {
                source: source(binding.specifier)?,
                imported: binding.imported.to_string(),
                members: facts.members.get(*local).filter(|_| !whole).cloned().flatten(),
            })
        });
    let loaded = facts.dynamic_imports.iter().filter_map(|specifier| {
        Some(Reference {
            source: source(specifier)?,
            imported: EVERYTHING.to_string(),
            members: None,
        })
    });
    Module {
        references: read.chain(loaded).collect(),
        edges,
    }
}
