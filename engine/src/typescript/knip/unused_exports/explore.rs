//! knip's graph explorer (`graph-explorer/operations/`): whether an export is imported, through re-exports and
//! namespaces (`isReferenced`), and whether it is only ever used through a namespace (`hasStrictlyNsReferences`).
use super::collect::{LOADER, Maps, OPAQUE, STAR};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The module graph as the explorer reads it: what imports each file (`importedBy`), the names each file exports
/// and the entry files.
pub(super) struct Graph<'g> {
    pub imported_by: &'g HashMap<PathBuf, Maps>,
    pub exports: &'g HashMap<PathBuf, BTreeSet<String>>,
    pub entries: &'g HashSet<PathBuf>,
}

/// `hasOnlyNsRefs` of `is-referenced.ts`.
fn has_only_ns_refs(file: &Maps) -> bool {
    if file.import_ns.is_empty() {
        return false;
    }
    file.import_ns.keys().all(|namespace| {
        let member = format!("{namespace}.");
        file.refs.contains(namespace) && !file.refs.iter().any(|reference| reference.starts_with(&member))
    })
}

fn joined(first: &str, rest: &[&str]) -> String {
    std::iter::once(first)
        .chain(rest.iter().copied())
        .collect::<Vec<_>>()
        .join(".")
}

/// `isReferenced`: whether `id` of `file` is imported, and the first entry file the walk passed through.
pub(super) fn is_referenced(graph: &Graph, file: &Path, id: &str, traverse_entries: bool) -> (bool, Option<PathBuf>) {
    referenced(graph, file, id, traverse_entries, false)
}

/// `isReferenced` of an enum member (`traverseEntries` and `treatStarAtEntryAsReferenced`).
pub(super) fn is_member_referenced(graph: &Graph, file: &Path, id: &str) -> bool {
    referenced(graph, file, id, true, true).0
}

fn referenced(
    graph: &Graph,
    file: &Path,
    id: &str,
    traverse_entries: bool,
    star_at_entry: bool,
) -> (bool, Option<PathBuf>) {
    let mut walk = Referenced {
        graph,
        traverse_entries,
        star_at_entry,
        seen: HashSet::new(),
        referenced: false,
        entry: None,
    };
    walk.down(file, id, false);
    (walk.referenced, walk.entry)
}

struct Referenced<'w, 'g> {
    graph: &'w Graph<'g>,
    traverse_entries: bool,
    star_at_entry: bool,
    seen: HashSet<PathBuf>,
    referenced: bool,
    entry: Option<PathBuf>,
}

impl<'g> Referenced<'_, 'g> {
    fn complete(&self) -> bool {
        self.referenced && (self.traverse_entries || self.entry.is_some())
    }

    fn follow(&mut self, sources: &'g BTreeSet<PathBuf>, id: &str, via_star: bool) -> bool {
        sources.iter().any(|source| self.down(source, id, via_star))
    }

    /// `walkDown`; `treatStarAtEntryAsReferenced` applies only when `star_at_entry` is set, as for enum members.
    fn down(&mut self, path: &Path, id: &str, via_star: bool) -> bool {
        let is_entry = self.graph.entries.contains(path);
        if is_entry && self.entry.is_none() {
            self.entry = Some(path.to_path_buf());
        }
        if self.complete() {
            return true;
        }
        if !self.seen.insert(path.to_path_buf()) {
            return false;
        }
        let parts: Vec<&str> = id.split('.').collect();
        let (identifier, rest) = (parts[0], &parts[1..]);
        if self.star_at_entry && is_entry && via_star && !rest.is_empty() {
            self.referenced = true;
            return self.complete();
        }
        let imported_by: &'g HashMap<PathBuf, Maps> = self.graph.imported_by;
        let Some(file) = imported_by.get(path).filter(|_| !identifier.is_empty()) else {
            return false;
        };
        if !self.referenced && self.direct(path, file, identifier, id) {
            self.referenced = true;
            if self.complete() {
                return true;
            }
        }
        if !self.referenced {
            let aliases = file
                .import_as
                .get(identifier)
                .into_iter()
                .flat_map(|aliases| aliases.keys());
            if aliases
                .into_iter()
                .any(|alias| file.refs.contains(&joined(alias, rest)))
            {
                self.referenced = true;
            }
            if self.complete() {
                return true;
            }
        }
        for namespace in file.import_ns.keys() {
            if !self.referenced && file.refs.contains(&format!("{namespace}.{id}")) {
                self.referenced = true;
                if self.complete() {
                    return true;
                }
            }
            for (alias, sources) in file.re_export_as.get(namespace).into_iter().flatten() {
                if self.follow(sources, &format!("{alias}.{id}"), via_star) {
                    return true;
                }
            }
            if let Some(sources) = file.re_export_ns.get(namespace)
                && self.follow(sources, &format!("{namespace}.{id}"), via_star)
            {
                return true;
            }
        }
        if is_entry && !self.traverse_entries {
            return false;
        }
        for (alias, sources) in file.re_export_as.get(identifier).into_iter().flatten() {
            if self.follow(sources, &joined(alias, rest), via_star) {
                return true;
            }
        }
        let followed = match (file.re_export.get(identifier), file.re_export.get(STAR)) {
            (Some(direct), _) => self.follow(direct, id, via_star),
            (None, Some(star)) => self.follow(star, id, true),
            (None, None) => false,
        };
        if followed {
            return true;
        }
        file.re_export_ns
            .iter()
            .any(|(namespace, sources)| self.follow(sources, &format!("{namespace}.{id}"), true))
    }

    /// `hasDirectReference`: an opaque or loader import, or the name imported and used.
    fn direct(&self, path: &Path, file: &Maps, identifier: &str, id: &str) -> bool {
        let loader = file.import.contains_key(LOADER);
        let has_default = self
            .graph
            .exports
            .get(path)
            .is_some_and(|names| names.contains("default"));
        let opaque = (file.import.contains_key(OPAQUE) || (loader && !has_default)) && !has_only_ns_refs(file);
        let used = identifier == id || file.refs.contains(id);
        let imported = file.import.contains_key(identifier) || file.import_as.contains_key(identifier);
        opaque || (loader && identifier == "default") || (used && imported)
    }
}

/// `hasStrictlyEnumReferences`: the enum is only ever used whole, never through one of its members.
pub(super) fn has_strictly_enum_references(file: &Maps, identifier: &str) -> bool {
    let member = format!("{identifier}.");
    file.refs.contains(identifier) && !file.refs.iter().any(|reference| reference.starts_with(&member))
}

/// `hasStrictlyNsReferences`: whether `id` of `file` is only reached through a namespace import that is used whole,
/// and the namespace.
pub(super) fn has_strictly_ns_references(graph: &Graph, file: &Path, id: &str) -> (bool, Option<String>) {
    let mut walk = Strict {
        graph,
        seen: HashSet::new(),
    };
    walk.down(file, graph.imported_by.get(file), id)
}

struct Strict<'w, 'g> {
    graph: &'w Graph<'g>,
    seen: HashSet<PathBuf>,
}

type Answer = (bool, Option<String>);

impl<'g> Strict<'_, 'g> {
    fn follow(&mut self, sources: &'g BTreeSet<PathBuf>, id: &str, namespace: &mut Option<String>) -> Option<Answer> {
        let imported_by: &'g HashMap<PathBuf, Maps> = self.graph.imported_by;
        for source in sources {
            let Some(file) = imported_by.get(source) else { continue };
            let result = self.down(source, Some(file), id);
            if !result.0 && result.1.is_some() {
                return Some(result);
            }
            if result.1.is_some() && namespace.is_none() {
                *namespace = result.1;
            }
        }
        None
    }

    fn down(&mut self, path: &Path, maps: Option<&'g Maps>, id: &str) -> Answer {
        let Some(maps) = maps else { return (false, None) };
        if !self.seen.insert(path.to_path_buf()) {
            return (false, None);
        }
        let mut namespace: Option<String> = None;
        for ns in maps.import_ns.keys() {
            let member = format!("{ns}.");
            if !maps.refs.contains(ns) || maps.refs.iter().any(|reference| reference.starts_with(&member)) {
                return (false, Some(ns.clone()));
            }
            namespace = Some(ns.clone());
            for (alias, sources) in maps.re_export_as.get(ns).into_iter().flatten() {
                if let Some(result) = self.follow(sources, alias, &mut namespace) {
                    return result;
                }
            }
        }
        let parts: Vec<&str> = id.split('.').collect();
        let mut steps: Vec<(&'g BTreeSet<PathBuf>, String)> = Vec::new();
        steps.extend(maps.re_export.get(id).map(|sources| (sources, id.to_string())));
        steps.extend(maps.re_export.get(STAR).map(|sources| (sources, id.to_string())));
        for (alias, sources) in maps.re_export_as.get(parts[0]).into_iter().flatten() {
            steps.push((sources, joined(alias, &parts[1..])));
        }
        for (ns, sources) in &maps.re_export_ns {
            steps.push((sources, format!("{ns}.{id}")));
        }
        steps.extend(maps.import.get(id).map(|sources| (sources, id.to_string())));
        for (alias, sources) in maps.import_as.get(id).into_iter().flatten() {
            steps.push((sources, alias.clone()));
        }
        for (sources, next) in steps {
            if let Some(result) = self.follow(sources, &next, &mut namespace) {
                return result;
            }
        }
        match namespace {
            Some(ns) => (true, Some(ns)),
            None => (false, None),
        }
    }
}
