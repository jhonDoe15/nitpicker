//! Imports that pass by the entry point of another component, although it exports what they import.
use super::view::{Edge, View};
use crate::engine::collation::locale_compare;
use crate::project::rows::Row;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::{below_root, under_root};
use std::collections::{HashMap, HashSet};

const RULE: &str = "public-alternative-bypass";
/// Folders that are no component: the foundations, and the name files at the root itself go by.
const NO_COMPONENTS: [&str; 3] = ["shared", "utils", "(root)"];
/// Files that wire the components together, so they import whatever they need.
const COMPOSITION_ROOTS: [&str; 3] = ["composition-root", "main", "server"];
const EXPORT: &str = "export";

fn component_of<'f>(file: &'f str, root: &str) -> Option<&'f str> {
    below_root(file, root)?.split_once('/').map(|(component, _)| component)
}

struct Components<'g> {
    root: String,
    production: HashSet<&'g str>,
    /// The entry point of each component that has one.
    entries: HashMap<&'g str, String>,
    composition_roots: HashSet<String>,
}

/// The requested root, or its `main` folder when all production code is in there.
fn root_of(sources: &[&str], requested: &str, layout: &Layout) -> String {
    let main = under_root(requested, "main");
    let under = |root: &str| {
        let root = root.to_string();
        move |file: &&&str| layout.is_source_under_root(file, &root)
    };
    let only_in_main = layout.source_roots.iter().any(|root| root == requested)
        && sources.iter().any(|file| under(&main)(&file))
        && !sources
            .iter()
            .filter(under(requested))
            .any(|file| below_root(file, &main).is_none());
    if only_in_main { main } else { requested.to_string() }
}

impl<'g> Components<'g> {
    fn new(view: &View<'g>, requested: &str, layout: &Layout) -> Components<'g> {
        let sources: Vec<&'g str> = view.files.iter().map(|file| file.source).collect();
        let root = root_of(&sources, requested, layout);
        let production: HashSet<&'g str> = sources
            .into_iter()
            .filter(|file| layout.is_source_under_root(file, &root))
            .collect();
        let extensions = &layout.extensions.entries;
        let components: HashSet<&'g str> = production
            .iter()
            .filter_map(|file| component_of(file, &root))
            .filter(|component| !NO_COMPONENTS.contains(component))
            .collect();
        let entry = |component: &'g str| {
            extensions
                .iter()
                .map(|extension| under_root(&root, &format!("{component}/index.{extension}")))
                .find(|file| production.contains(file.as_str()))
                .map(|file| (component, file))
        };
        Components {
            entries: components.into_iter().filter_map(entry).collect(),
            composition_roots: COMPOSITION_ROOTS
                .iter()
                .flat_map(|name| extensions.iter().map(move |extension| format!("{name}.{extension}")))
                .collect(),
            production,
            root,
        }
    }

    /// The entry point the import should have gone through, `None` for one that is fine as it is.
    fn passed_by(&self, edge: &Edge) -> Option<&str> {
        if !(self.production.contains(edge.source) && self.production.contains(edge.target)) {
            return None;
        }
        let target = component_of(edge.target, &self.root)?;
        let entry = self.entries.get(target)?;
        let wires = below_root(edge.source, &self.root).is_some_and(|file| self.composition_roots.contains(file));
        let is_fine = wires || component_of(edge.source, &self.root) == Some(target) || edge.target == entry;
        (!is_fine).then_some(entry)
    }
}

/// What each entry point exports from other files, directly or through them.
struct Exports<'g> {
    targets: HashMap<&'g str, Vec<&'g str>>,
    reached: HashMap<String, HashSet<&'g str>>,
}

impl<'g> Exports<'g> {
    fn new(view: &View<'g>, root: &str) -> Exports<'g> {
        let mut targets: HashMap<&str, Vec<&str>> = HashMap::new();
        for file in view.files.iter().filter(|file| below_root(file.source, root).is_some()) {
            let exported = file
                .imports
                .iter()
                .filter(|import| import.dependency.dependency_types.iter().any(|kind| kind == EXPORT))
                .map(|import| import.target)
                .filter(|target| below_root(target, root).is_some());
            targets.entry(file.source).or_default().extend(exported);
        }
        Exports {
            targets,
            reached: HashMap::new(),
        }
    }

    fn reach(&mut self, entry: &str, target: &str) -> bool {
        if !self.reached.contains_key(entry) {
            let mut found: HashSet<&'g str> = HashSet::new();
            let mut pending: Vec<&'g str> = self.targets.get(entry).cloned().unwrap_or_default();
            while let Some(file) = pending.pop() {
                if found.insert(file) {
                    pending.extend(self.targets.get(file).into_iter().flatten());
                }
            }
            self.reached.insert(entry.to_string(), found);
        }
        self.reached[entry].contains(target)
    }
}

/// The findings of one source root.
pub fn findings(view: &View, requested: &str, layout: &Layout) -> Vec<Row> {
    let components = Components::new(view, requested, layout);
    let mut exports = Exports::new(view, &components.root);
    let mut passed: Vec<(Edge, &str)> = Vec::new();
    for edge in view.edges(&components.root) {
        if let Some(entry) = components.passed_by(&edge)
            && exports.reach(entry, edge.target)
        {
            passed.push((edge, entry));
        }
    }
    passed.sort_by(|(left, _), (right, _)| {
        locale_compare(left.source, right.source).then_with(|| locale_compare(left.target, right.target))
    });
    let row = |(edge, entry): (Edge, &str)| {
        let kind = if edge.type_only { "type-only" } else { "runtime" };
        let message = format!("Import {} through {entry} ({kind})", edge.target);
        Row::enforceable(RULE, edge.source, format!("target:{}", edge.target), message)
    };
    passed.into_iter().map(row).collect()
}
