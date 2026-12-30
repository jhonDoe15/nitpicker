//! The rules over all production modules of a project, which need its definitions and how its modules link to each
//! other: copies, names that collide, edits of one of two copies, modules that repeat parts, another feature's
//! persistence, components of a library and icons.
mod definition;
pub mod files;
pub mod links;
mod persistence;
pub mod rules;
#[cfg(test)]
mod tests;

use super::families;
use super::reuse::{Form, definitions_of, modules};
use crate::pass::Opened;
use crate::project::exceptions::Exceptions;
use crate::project::facts::{self, Context, Import, Source, unique};
use crate::project::features::{Face, Roles, typescript};
use crate::project::rows::Row;
use crate::project::rows::ruled::RuleRows;
use crate::typescript::runner::Project;
use definition::Home;
use links::{Links, Written};
use persistence::Persistence;
use rules::baseline::Baseline;
use rules::library_components::{self, is_component_name};
use rules::scope::{ICON_PACKAGES, Packages, REACT_PACKAGES};
use rules::{foreign_persistence, icon_assets};
use serde_json::Value;
use std::sync::Arc;

const PASS: &str = "structure";

/// What the rules read of one file.
pub struct Module {
    source: Source,
    imports: Vec<Import>,
    persistence: Option<Persistence>,
    components: Option<library_components::Module>,
}

/// How the files are read.
pub struct Reader {
    project: Arc<Project>,
    links: Arc<Links>,
    baseline: Baseline,
    packages: Packages,
    has_components: bool,
}

impl Reader {
    pub fn of(project: &Arc<Project>, links: &Arc<Links>) -> Result<Reader, String> {
        let packages = Packages::of(&project.root);
        Ok(Reader {
            baseline: project.fact("baseline")?,
            has_components: uses_react(project.policy.at(&["react", "enabled"]), &packages),
            packages,
            project: project.clone(),
            links: links.clone(),
        })
    }

    fn form(&self) -> Form {
        if self.baseline.exists() {
            Form::Compared
        } else {
            Form::Alone
        }
    }

    fn module(&self, path: &str, package: &str, text: &str, opened: &Opened) -> Result<Module, String> {
        opened.script(text, |file| {
            if !file.has_tree {
                return Err(file.errors.join("; "));
            }
            let tree = file.tree();
            let imports = modules::imports(file);
            let dynamic = modules::dynamic_imports(file.halves, tree);
            let exports = modules::exports(file);
            let found = definitions_of(file, tree, self.form());
            let written = Written {
                imports: &imports,
                dynamic: &dynamic,
                exports: &exports,
            };
            let home = Home {
                path,
                halves: file.halves,
                exports: &exports,
                links: &self.links,
            };
            let linked = self.links.imports(&written, path);
            let persistence = persistence::persistence(&imports, &dynamic);
            let is_component =
                |found: &&super::reuse::definitions::Definition| found.component && is_component_name(&found.name);
            let components = found
                .iter()
                .filter(is_component)
                .map(|found| (found.name.clone(), found.line as usize));
            let components: Vec<(String, usize)> = components.collect();
            let definitions = found
                .into_iter()
                .map(|found| home.definition(found, self.form()))
                .collect();
            Ok(Module {
                source: Source {
                    path: path.to_string(),
                    package: package.to_string(),
                    definitions,
                },
                imports: linked,
                persistence,
                components: self.has_components.then(|| library_components::Module {
                    path: path.to_string(),
                    package: package.to_string(),
                    jsx_tags: modules::jsx_tags(file, tree),
                    imports,
                    exports,
                    components,
                }),
            })
        })
    }

    /// A file without a tree has no module. The metrics of the same run name it as one that cannot be read.
    pub fn read(&self, (path, package): (&str, &str), opened: &Opened) -> Option<Module> {
        let read = || {
            let text = self.project.text(path)?;
            self.module(path, package, text.strip_prefix('\u{feff}').unwrap_or(&text), opened)
        };
        crate::engine::guard::file(PASS, path, read).and_then(|read| read).ok()
    }
}

/// The modules by what each rule reads of them.
#[derive(Default)]
struct Modules {
    sources: Vec<Source>,
    imports: Vec<Import>,
    persistence: Vec<(String, Persistence)>,
    components: Vec<library_components::Module>,
}

impl Modules {
    fn of(read: Vec<Module>) -> Modules {
        let mut found = Modules::default();
        for module in read {
            let stores = module.persistence.map(|kind| (module.source.path.clone(), kind));
            found.persistence.extend(stores);
            found.imports.extend(module.imports);
            found.components.extend(module.components);
            found.sources.push(module.source);
        }
        let known: std::collections::HashSet<&str> = found.sources.iter().map(|source| &*source.path).collect();
        found.imports.retain(|import| known.contains(&*import.to));
        facts::mark_used(&mut found.sources, &found.imports);
        found
    }
}

/// Whether the project renders with React: what it says itself, else whether it depends on it.
pub fn uses_react(enabled: &Value, packages: &Packages) -> bool {
    match enabled {
        Value::Null => packages.first_of(REACT_PACKAGES).is_some(),
        enabled => *enabled != Value::Bool(false),
    }
}

fn definition_rows(project: &Project, modules: &Modules, baseline: &Baseline, exceptions: &Exceptions) -> Vec<Row> {
    let context = Context {
        exceptions,
        duplicates_across_packages: false,
        siblings_across_packages: false,
    };
    let sources = &modules.sources;
    let copies = || facts::copies::duplicate_definitions(sources, &context, None);
    let collisions = || facts::collisions::name_collisions(sources, &modules.imports, &context, |_| None);
    let siblings = || {
        if !baseline.exists() {
            return Vec::new();
        }
        facts::siblings::edited_siblings(sources, &context, |file| baseline.read(&project.root, file))
    };
    let ((copies, collisions), (siblings, families)) = rayon::join(
        || rayon::join(copies, collisions),
        || rayon::join(siblings, || families::findings(sources)),
    );
    let mut ruled = RuleRows::new(exceptions, |_| true);
    let families = families.into_iter().filter_map(|found| ruled.row(found.into()));
    [copies, collisions, siblings, families.collect()].concat()
}

/// The findings, with what the reader read of the files of `files::production`, in their order.
pub fn rows(reader: &Reader, read: Vec<Module>, exceptions: &Exceptions) -> Result<Vec<Row>, String> {
    let Reader {
        project,
        links,
        baseline,
        packages,
        ..
    } = reader;
    let roles = Roles::new(
        &typescript::layout_of(&project.policy, &project.layout)?,
        Face::TypeScript,
    )?;
    let modules = Modules::of(read);
    let mut rows = definition_rows(project, &modules, baseline, exceptions);
    let stored = foreign_persistence::Modules {
        persistence: modules
            .persistence
            .iter()
            .map(|(file, kind)| (file.as_str(), *kind))
            .collect(),
        imports: &modules.imports,
    };
    rows.extend(foreign_persistence::rows(&stored, &roles, exceptions));
    if reader.has_components {
        let library = library_components::rows(&modules.components, links, &project.root, exceptions);
        rows.extend(library);
        let named = project.policy.at(&["react", "iconPackage"]).as_str();
        if let Some(package) = named.or_else(|| packages.first_of(ICON_PACKAGES)) {
            rows.extend(icon_assets::rows(project, package, exceptions)?);
        }
    }
    Ok(unique(rows))
}
