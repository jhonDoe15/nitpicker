//! Which imported names of a file stand for a target. Many files import the same name from the same module, and all
//! of those imports stand for the same thing, so the compiler is asked once for each module and name.
use super::Analysis;
use super::paths;
use super::resolve::target_of;
use super::syntax::text;
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;

const DEFAULT: &str = "default";

/// What decides the module a specifier names: the scope and extension of the file it is written in, and its text, with
/// a relative one joined to the folder of the file (with a final slash when it names a folder: `.` never means the file
/// `b.ts` beside the folder `b`, and `../b` does). The scope is the nearest folder above the file that holds a
/// `package.json` or `node_modules`: the compiler looks for packages and the module format from there upwards.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Place {
    scope: String,
    extension: String,
    specifier: String,
}

/// An imported name and the module it comes from. A default import, or one from a module the compiler does not
/// find, is told apart by its place: what it stands for depends on the module format of the importing file.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Source {
    Module(u64, String),
    Place(Place, String),
}

/// The answers of the run so far.
#[derive(Default)]
pub struct Imports {
    scopes: HashMap<String, String>,
    modules: HashMap<Place, Option<u64>>,
    targets: HashMap<Source, Option<usize>>,
}

struct Binding {
    local: u32,
    name: String,
    /// Where it comes from; none when the import has attributes, which may change the module it names.
    place: Option<Place>,
}

/// The local names that imports of a file declare, and the names of its namespace imports.
#[derive(Default)]
pub struct ImportedNames {
    pub targets: HashSet<String>,
    pub namespaces: HashSet<String>,
}

struct Statements {
    bindings: Vec<Binding>,
    specifiers: Vec<(Place, u32)>,
    namespaces: HashSet<String>,
}

fn starts_scope(folder: &str) -> bool {
    let folder = Path::new(folder);
    folder.parent().is_none() || folder.join("package.json").exists() || folder.join("node_modules").exists()
}

fn joined(folder: &str, written: String) -> String {
    let first = written.split('/').next();
    if !matches!(first, Some("." | "..")) {
        return written;
    }
    let names_folder = matches!(written.rsplit('/').next(), Some("." | ".."));
    paths::join(folder, &if names_folder { format!("{written}/") } else { written })
}

impl Imports {
    fn scope_of(&mut self, folder: &str) -> String {
        if let Some(known) = self.scopes.get(folder) {
            return known.clone();
        }
        let parent = paths::dirname(folder);
        let scope = if parent == folder || starts_scope(folder) {
            folder.to_string()
        } else {
            self.scope_of(parent)
        };
        self.scopes.insert(folder.to_string(), scope.clone());
        scope
    }

    /// The place of an import and the node of its specifier; none when it has attributes, which may change the module.
    fn place_of(&mut self, path: &str, table: &NodeTable, statement: u32) -> Option<(Place, u32)> {
        if table.child(statement, "attributes").is_some() {
            return None;
        }
        let node = table
            .child(statement, "moduleSpecifier")
            .filter(|specifier| table.kind(*specifier) == K::STRING_LITERAL)?;
        let folder = paths::dirname(path);
        let extension = path
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'))
            .map_or("", |(_, extension)| extension);
        let written = text(table, node);
        let specifier = joined(folder, written);
        Some((
            Place {
                scope: self.scope_of(folder),
                extension: extension.to_string(),
                specifier,
            },
            node,
        ))
    }
}

fn statements_of(imports: &mut Imports, path: &str, table: &NodeTable) -> Statements {
    let mut found = Statements {
        bindings: Vec::new(),
        specifiers: Vec::new(),
        namespaces: HashSet::new(),
    };
    for statement in table
        .listed(ROOT, "statements")
        .into_iter()
        .filter(|statement| table.kind(*statement) == K::IMPORT_DECLARATION)
    {
        let Some(clause) = table.child(statement, "importClause") else {
            continue;
        };
        let bindings = table.child(clause, "namedBindings");
        if let Some(namespace) = bindings.filter(|bindings| table.kind(*bindings) == K::NAMESPACE_IMPORT) {
            found
                .namespaces
                .extend(table.child(namespace, "name").map(|name| text(table, name)));
        }
        let placed = imports.place_of(path, table, statement);
        let place = placed.as_ref().map(|(place, _)| place.clone());
        let known = found.bindings.len();
        if let Some(local) = table.child(clause, "name") {
            found.bindings.push(Binding {
                local,
                name: DEFAULT.to_string(),
                place: place.clone(),
            });
        }
        let named = bindings
            .filter(|bindings| table.kind(*bindings) == K::NAMED_IMPORTS)
            .map(|bindings| table.listed(bindings, "elements"))
            .unwrap_or_default();
        for element in named {
            let Some(local) = table.child(element, "name") else {
                continue;
            };
            let imported = table.child(element, "propertyName").unwrap_or(local);
            found.bindings.push(Binding {
                local,
                name: text(table, imported),
                place: place.clone(),
            });
        }
        if found.bindings[known..].iter().any(|binding| binding.name != DEFAULT) {
            found.specifiers.extend(placed);
        }
    }
    found
}

/// Asks in one go for the modules of the specifiers no earlier file had.
fn learn_modules(
    analysis: &mut Analysis,
    path: &str,
    table: &NodeTable,
    specifiers: Vec<(Place, u32)>,
) -> Result<(), String> {
    let mut missing: Vec<(Place, String)> = Vec::new();
    for (place, node) in specifiers {
        if !analysis.imports.modules.contains_key(&place) && !missing.iter().any(|(known, _)| *known == place) {
            missing.push((place, table.handle(node, path)));
        }
    }
    let handles: Vec<String> = missing.iter().map(|(_, handle)| handle.clone()).collect();
    if analysis.session.symbols_ahead(&handles).is_err() {
        return Ok(());
    }
    for (place, handle) in missing {
        let module = analysis.session.symbol_at(&handle)?.map(|module| module.id);
        analysis.imports.modules.insert(place, module);
    }
    Ok(())
}

fn source_of(imports: &Imports, binding: &Binding) -> Option<Source> {
    let place = binding.place.as_ref()?;
    let module = imports
        .modules
        .get(place)
        .copied()
        .flatten()
        .filter(|_| binding.name != DEFAULT);
    Some(match module {
        Some(module) => Source::Module(module, binding.name.clone()),
        None => Source::Place(place.clone(), binding.name.clone()),
    })
}

/// Asks in one go for the symbols of these identifiers and for what the aliases among them stand for.
pub fn symbols_ahead(analysis: &mut Analysis, path: &str, table: &NodeTable, identifiers: &[u32]) {
    let handles: Vec<String> = identifiers.iter().map(|node| table.handle(*node, path)).collect();
    if analysis.session.symbols_ahead(&handles).is_err() {
        return;
    }
    let found: Vec<Rc<Symbol>> = handles
        .iter()
        .filter_map(|handle| analysis.session.known_symbol_at(handle).flatten())
        .collect();
    let _ = analysis.session.aliased_ahead(found.iter().map(|symbol| &**symbol));
}

/// The local names of a file's imports that resolve to a target, and the names of its namespace imports; none when
/// the project has no target to find.
pub fn imported_names(analysis: &mut Analysis, path: &str, table: &NodeTable) -> Result<ImportedNames, String> {
    if analysis.registry.targets.is_empty() {
        return Ok(ImportedNames::default());
    }
    let Statements {
        bindings,
        specifiers,
        namespaces,
    } = statements_of(&mut analysis.imports, path, table);
    let mut names = ImportedNames {
        targets: HashSet::new(),
        namespaces,
    };
    learn_modules(analysis, path, table, specifiers)?;
    let sources: Vec<Option<Source>> = bindings
        .iter()
        .map(|binding| source_of(&analysis.imports, binding))
        .collect();
    let is_known = |analysis: &Analysis, source: &Option<Source>| {
        source
            .as_ref()
            .is_some_and(|source| analysis.imports.targets.contains_key(source))
    };
    let unknown: Vec<u32> = bindings
        .iter()
        .zip(&sources)
        .filter(|(_, source)| !is_known(analysis, source))
        .map(|(binding, _)| binding.local)
        .collect();
    symbols_ahead(analysis, path, table, &unknown);
    for (binding, source) in bindings.iter().zip(sources) {
        let known = source
            .as_ref()
            .and_then(|source| analysis.imports.targets.get(source).copied());
        let target = match known {
            Some(target) => target,
            None => target_of(analysis, path, table, binding.local)?,
        };
        if let Some(source) = source {
            analysis.imports.targets.insert(source, target);
        }
        if target.is_some() {
            names.targets.insert(text(table, binding.local));
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_specifier_that_names_a_folder_is_not_the_file_beside_it() {
        let place = |folder: &str, written: &str| joined(folder, written.to_string());
        assert_eq!(place("/src", "./b"), "/src/b");
        assert_eq!(place("/src/c", "../b"), "/src/b");
        for (folder, written) in [("/src/b", "."), ("/src/b/c", ".."), ("/src", "./b/"), ("/src", "./b/.")] {
            assert_eq!(place(folder, written), "/src/b/", "{written}");
        }
        assert_eq!(place("/src", "b"), "b");
        assert_eq!(place("/src", ".hidden"), ".hidden");
    }
}
