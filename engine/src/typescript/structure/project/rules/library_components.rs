//! `redefined-library-component`: a component of the project with the name of one that a package it depends on gives
//! and that other files render.
use super::super::links::{Links, Target};
use super::scope::{ICON_PACKAGES, Packages};
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::rows::Row;
use crate::typescript::structure::reuse::modules::{Exports, Import};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const RULE: &str = "redefined-library-component";
const FIX: &str = "Use that one.";

/// What the rule reads of a module.
pub struct Module {
    pub path: String,
    pub package: String,
    pub imports: Vec<Import>,
    pub exports: Exports,
    pub jsx_tags: Vec<String>,
    /// The components it defines, each with its line.
    pub components: Vec<(String, usize)>,
}

/// Whether a name is written as a component's: `Button`, and not `BUTTON` or `useButton`.
pub fn is_component_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.contains(|character: char| character.is_ascii_lowercase())
        && name.chars().all(|character| character.is_ascii_alphanumeric())
}

fn package_name(specifier: &str) -> &str {
    let slashes = if specifier.starts_with('@') { 1 } else { 0 };
    let end = specifier.match_indices('/').nth(slashes).map(|(at, _)| at);
    &specifier[..end.unwrap_or(specifier.len())]
}

fn rendered_names<'m>(import: &'m Import, module: &'m Module) -> Vec<&'m str> {
    if import.type_only {
        return Vec::new();
    }
    let is_rendered = |local: &str| module.jsx_tags.iter().any(|tag| tag == local);
    let named = import
        .named
        .iter()
        .filter(|name| !name.type_only && is_rendered(&name.local));
    let deep = import.specifier.rsplit_once('/').map(|(_, last)| last);
    let deep = deep.filter(|last| import.default_name.as_deref() == Some(*last) && is_rendered(last));
    let names = named.map(|name| name.imported.as_str()).chain(deep);
    names.filter(|name| is_component_name(name)).collect()
}

struct Library<'m> {
    /// The files that render each component, by its name and package.
    rendered: HashMap<&'m str, HashMap<&'m str, HashSet<&'m str>>>,
    /// The package of the project that a package's source is in.
    homes: HashMap<&'m str, &'m str>,
}

struct Project<'m> {
    links: &'m Links,
    modules: HashMap<&'m str, &'m Module>,
}

impl<'m> Project<'m> {
    fn library(&self, modules: &'m [Module], root: &Path) -> Library<'m> {
        let mut library = Library {
            rendered: HashMap::new(),
            homes: HashMap::new(),
        };
        let own = Packages::of(root);
        let mut known: HashMap<&str, HashSet<String>> = HashMap::new();
        for module in modules {
            let dependencies = known.entry(&module.package).or_insert_with(|| {
                let names = Packages::of(&root.join(&module.package));
                (names.dependencies().into_iter().chain(own.dependencies()))
                    .map(String::from)
                    .collect()
            });
            for import in &module.imports {
                let names = rendered_names(import, module);
                let package = package_name(&import.specifier);
                if names.is_empty() || !dependencies.contains(package) || ICON_PACKAGES.contains(&package) {
                    continue;
                }
                let Target::Package(source) = self.links.target(&import.specifier, &module.path) else {
                    continue;
                };
                if let Some(home) = source.and_then(|source| self.modules.get(&*source)) {
                    library.homes.insert(package, &home.package);
                }
                for name in names {
                    let packages = library.rendered.entry(name).or_default();
                    packages.entry(package).or_default().insert(&module.path);
                }
            }
        }
        library
    }

    /// The packages a module gets something from, itself or through modules that pass on what they import.
    fn reached(&self, module: &'m Module) -> HashSet<&'m str> {
        let mut seen = HashSet::from([module.path.as_str()]);
        let mut open: Vec<(&str, &str)> = (module.imports.iter())
            .map(|import| (import.specifier.as_str(), module.path.as_str()))
            .collect();
        let mut packages = HashSet::new();
        while let Some((specifier, from)) = open.pop() {
            match self.links.target(specifier, from) {
                Target::Package(_) => {
                    packages.insert(package_name(specifier));
                }
                Target::File(file) => {
                    if let Some(next) = self.modules.get(&*file)
                        && seen.insert(&next.path)
                    {
                        open.extend(
                            passed_on(next)
                                .into_iter()
                                .map(|specifier| (specifier, next.path.as_str())),
                        );
                    }
                }
                Target::Unknown => {}
            }
        }
        packages
    }
}

/// The modules whose names a module exports again.
fn passed_on(module: &Module) -> Vec<&str> {
    let exports = &module.exports;
    let locals: HashSet<&str> = exports.locals.iter().map(|export| export.local.as_str()).collect();
    let is_passed_on = |import: &&Import| {
        let whole = import.default_name.iter().chain(&import.namespace_name);
        whole
            .chain(import.named.iter().map(|name| &name.local))
            .any(|local| locals.contains(local.as_str()))
    };
    let reexports = exports.reexports.iter().map(|export| export.specifier.as_str());
    let namespaces = exports.namespaces.iter().map(|export| export.specifier.as_str());
    let imports = module
        .imports
        .iter()
        .filter(is_passed_on)
        .map(|import| import.specifier.as_str());
    reexports.chain(namespaces).chain(imports).collect()
}

fn row(module: &Module, (name, line): (&str, usize), (package, files): (&str, usize)) -> Row {
    let count = if files == 1 {
        "1 file".to_string()
    } else {
        format!("{files} files")
    };
    let entry = Entry {
        rule: RULE,
        path: &module.path,
        ..Entry::default()
    };
    let message = format!(
        "{name} is already rendered from {package} in {count}. {FIX} {}",
        entry.sentence()
    );
    Row::enforceable(RULE, &*module.path, format!("component:{name}"), message)
        .allowed_form(FIX)
        .symbol(name)
        .line(line)
}

pub fn rows(modules: &[Module], links: &Links, root: &Path, exceptions: &Exceptions) -> Vec<Row> {
    let project = Project {
        links,
        modules: modules.iter().map(|module| (module.path.as_str(), module)).collect(),
    };
    let library = project.library(modules, root);
    let mut rows = Vec::new();
    let has_components = |module: &&Module| {
        (module.path.ends_with(".jsx") || module.path.ends_with(".tsx")) && !exceptions.excepts(RULE, &[&module.path])
    };
    for module in modules.iter().filter(has_components) {
        for (name, line) in &module.components {
            let Some(packages) = library.rendered.get(name.as_str()) else {
                continue;
            };
            let mut packages: Vec<(&str, usize)> = (packages.iter())
                .filter(|(package, _)| library.homes.get(*package) != Some(&module.package.as_str()))
                .map(|(package, files)| (*package, files.len()))
                .collect();
            packages.sort_by(|left, right| {
                let by_name = || crate::engine::collation::locale_compare(left.0, right.0);
                right.1.cmp(&left.1).then_with(by_name)
            });
            let Some(first) = packages.first() else {
                continue;
            };
            let reached = project.reached(module);
            if packages.iter().all(|(package, _)| !reached.contains(package)) {
                rows.push(row(module, (name, *line), *first));
            }
        }
    }
    rows
}
