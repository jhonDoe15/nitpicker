//! `analysis/imported/module-exports.mts`: what a file exports by itself, and what it passes on with `export *`.
use super::{DEFAULT, module_name};
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::rules::loop_repeats::names::pattern_names;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::view::{Node, View};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

const MAX_FILES: usize = 100;

/// `namedExport`: the name inside the file, and the file it is passed on from.
pub struct NamedExport {
    pub local: String,
    pub source: Option<String>,
}

fn statements<'s>(view: &'s View, kind: &'static str) -> impl Iterator<Item = Node<'s>> + use<'s> {
    view.program()
        .nodes("body")
        .into_iter()
        .filter(move |statement| statement.is(kind))
}

pub fn named_export(view: &View, name: &str) -> Option<NamedExport> {
    statements(view, "ExportNamedDeclaration").find_map(|statement| {
        let specifiers = statement.nodes("specifiers").into_iter();
        let mut named = specifiers.filter(|specifier| module_name(specifier.node("exported")).as_deref() == Some(name));
        let local = module_name(named.next()?.node("local"))?;
        Some(NamedExport {
            local,
            source: module_name(statement.node("source")),
        })
    })
}

pub fn default_export(view: &View) -> Option<Node<'_>> {
    statements(view, "ExportDefaultDeclaration").next()?.node("declaration")
}

/// The names a file exports by itself, and the files its `export *` lead to.
struct Exports {
    names: HashSet<String>,
    stars: Vec<PathBuf>,
}

/// Read once per run: a barrel is asked for every name that is imported from it. `None` is a file that cannot be read.
static EXPORTS: LazyLock<Mutex<HashMap<PathBuf, Option<Arc<Exports>>>>> = LazyLock::new(Default::default);

fn declared_names(statement: Node) -> Vec<String> {
    let Some(declaration) = statement.node("declaration") else {
        return Vec::new();
    };
    if declaration.is("VariableDeclaration") {
        let declarators = declaration.nodes("declarations").into_iter();
        return declarators
            .flat_map(|declarator| pattern_names(declarator.node("id")))
            .collect();
    }
    name_of(declaration.node("id")).into_iter().collect()
}

fn exported_names(view: &View) -> HashSet<String> {
    let named = statements(view, "ExportNamedDeclaration").flat_map(|statement| {
        let specifiers = statement.nodes("specifiers").into_iter();
        specifiers
            .filter_map(|specifier| module_name(specifier.node("exported")))
            .chain(declared_names(statement))
    });
    named
        .chain(statements(view, "ExportAllDeclaration").filter_map(|all| module_name(all.node("exported"))))
        .collect()
}

fn star_sources(view: &View) -> Vec<String> {
    let passed_on = statements(view, "ExportAllDeclaration").filter(|all| all.node("exported").is_none());
    passed_on.filter_map(|all| module_name(all.node("source"))).collect()
}

fn exports_of(file: &Path) -> Option<Arc<Exports>> {
    let known = EXPORTS.lock().expect("lock").get(file).cloned();
    let exports = known.unwrap_or_else(|| {
        let read = |view: &View| {
            let sources = star_sources(view).into_iter();
            let stars = sources
                .filter_map(|source| Modules::shared().followed(&source, file))
                .collect();
            Arc::new(Exports {
                names: exported_names(view),
                stars,
            })
        };
        let text = std::fs::read(file)
            .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes))
            .ok();
        let found = text.and_then(|text| {
            with_side_parsed(&file.to_string_lossy(), &text, |parsed| {
                read(&View::of(parsed.program, parsed.halves))
            })
        });
        EXPORTS.lock().expect("lock").insert(file.to_path_buf(), found.clone());
        found
    });
    if exports.is_none() {
        note_unread(file);
    }
    exports
}

/// `passesOn`: whether the file has the name from an `export *` only.
pub fn passes_on(view: &View, name: &str) -> bool {
    name != DEFAULT && !star_sources(view).is_empty() && !exported_names(view).contains(name)
}

/// `starSource`: the first file that exports the name itself. A name that two of them declare cannot be imported, so
/// a second one only passes the same name on.
pub fn star_source(start: &Path, name: &str) -> Option<PathBuf> {
    let mut visited = HashSet::from([start.to_path_buf()]);
    let mut waiting = VecDeque::from(exports_of(start)?.stars.clone());
    while let Some(file) = waiting.pop_front() {
        if visited.len() > MAX_FILES {
            return None;
        }
        let Some(exports) = Some(&file)
            .filter(|file| !visited.contains(*file))
            .and_then(|file| exports_of(file))
        else {
            continue;
        };
        if exports.names.contains(name) {
            return Some(file);
        }
        waiting.extend(exports.stars.iter().cloned());
        visited.insert(file);
    }
    None
}

/// The file that exports the name itself: this one, or one that its `export *` lead to.
pub fn exporter(file: &Path, name: &str) -> Option<PathBuf> {
    if exports_of(file)?.names.contains(name) {
        Some(file.to_path_buf())
    } else {
        star_source(file, name)
    }
}
