//! Which files load which others, directly or through more files.
use super::Analysis;
use super::outside::production_files;
use super::paths;
use super::syntax::text;
use crate::typescript::types::nodes::{ROOT, parse_handle};
use crate::typescript::types::tables::kind as K;
use std::collections::{HashMap, HashSet};

/// The files that load a file, by its path.
pub struct Loads {
    by: HashMap<String, Vec<String>>,
}

impl Loads {
    pub fn of_project(analysis: &mut Analysis) -> Result<Loads, String> {
        let mut modules: HashMap<String, Option<String>> = HashMap::new();
        let mut by: HashMap<String, Vec<String>> = HashMap::new();
        for path in production_files(analysis) {
            let table = analysis.table(&path)?;
            let mut named = Vec::new();
            for node in ROOT..table.count() {
                let specifier = match table.kind(node) {
                    K::IMPORT_DECLARATION | K::EXPORT_DECLARATION => table.child(node, "moduleSpecifier"),
                    K::CALL_EXPRESSION
                        if table.child(node, "expression").is_some_and(|callee| {
                            table.kind(callee) == K::IMPORT_KEYWORD || table.node_text(callee) == "require"
                        }) =>
                    {
                        table.listed(node, "arguments").first().copied()
                    }
                    _ => None,
                };
                if let Some(specifier) = specifier.filter(|specifier| table.kind(*specifier) == K::STRING_LITERAL) {
                    let written = text(&table, specifier);
                    let folder = paths::dirname(&path);
                    // `@/part` is another file in each package of a workspace.
                    let is_relative = written.starts_with('.');
                    let key = if is_relative {
                        paths::join(folder, &written)
                    } else {
                        format!("{folder} {written}")
                    };
                    named.push((key, table.handle(specifier, &path)));
                }
            }
            let missing = named.iter().filter(|(key, _)| !modules.contains_key(key));
            analysis
                .session
                .symbols_ahead(&missing.map(|(_, handle)| handle.clone()).collect::<Vec<_>>())?;
            for (key, handle) in named {
                if !modules.contains_key(&key) {
                    let module = analysis.session.symbol_at(&handle)?;
                    let file = module.as_ref().and_then(|module| module.declarations.first());
                    let file = file
                        .and_then(|file| parse_handle(file))
                        .map(|(_, _, path)| path.to_string());
                    modules.insert(key.clone(), file);
                }
                if let Some(module) = &modules[&key] {
                    by.entry(module.clone()).or_default().push(path.clone());
                }
            }
        }
        Ok(Loads { by })
    }

    /// The file itself and every file that loads it, directly or through others.
    pub fn loaders_of(&self, path: &str) -> HashSet<String> {
        let mut found = HashSet::from([path.to_string()]);
        let mut pending = vec![path.to_string()];
        while let Some(path) = pending.pop() {
            for loader in self.by.get(&path).into_iter().flatten() {
                if found.insert(loader.clone()) {
                    pending.push(loader.clone());
                }
            }
        }
        found
    }
}
