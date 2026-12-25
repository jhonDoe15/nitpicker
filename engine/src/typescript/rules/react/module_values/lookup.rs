//! `module-values/module-facts.mts` `localValue` and `calleeBinding`: what a name stands for, followed through
//! imports and re-exports of project files.
use super::facts::{DEFAULT_EXPORT, Facts, ImportedName, NAMESPACE_IMPORT, Target, facts_of};
use super::shapes::{Callee, Shape};
use crate::typescript::resolve::Modules;
use crate::typescript::resolve::{note_unread, with_side_parsed};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

const MAX_LOOKUPS: usize = 8;
const MAX_CHARACTERS: usize = 1_000_000;

static CACHE: LazyLock<Mutex<HashMap<PathBuf, Result<Arc<Facts>, bool>>>> = LazyLock::new(Default::default);

/// `ResolvedValue`.
#[derive(Clone, Debug)]
pub enum Resolved {
    Package(ImportedName),
    Value { facts: Arc<Facts>, shape: Shape },
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Local,
    Export,
}

struct Lookup {
    facts: Arc<Facts>,
    name: String,
    scope: Scope,
}

enum Step {
    Next(Lookup),
    Found(Resolved),
    Nothing,
}

/// The facts, `Err(true)` when the file does not parse cleanly, `Err(false)` when it is not read at all.
fn read_facts(file: &Path) -> Result<Arc<Facts>, bool> {
    let bytes = std::fs::read(file).map_err(|_| false)?;
    let text = crate::engine::encoding::typescript_lossy(&bytes);
    if text.encode_utf16().count() > MAX_CHARACTERS {
        return Err(false);
    }
    let path = file.to_string_lossy();
    with_side_parsed(&path, &text, |parsed| Arc::new(facts_of(&path, parsed.program))).ok_or(true)
}

fn facts_of_file(file: &Path) -> Option<Arc<Facts>> {
    let known = CACHE.lock().expect("lock").get(file).cloned();
    let facts = known.unwrap_or_else(|| {
        let facts = read_facts(file);
        CACHE.lock().expect("lock").insert(file.to_path_buf(), facts.clone());
        facts
    });
    if matches!(facts, Err(true)) {
        note_unread(file);
    }
    facts.ok()
}

fn import_step(facts: &Facts, binding: &ImportedName) -> Step {
    let Some(file) = Modules::shared().project_file(&binding.source, Path::new(&facts.file)) else {
        return Step::Found(Resolved::Package(binding.clone()));
    };
    match facts_of_file(&file) {
        Some(target) => Step::Next(Lookup {
            facts: target,
            name: binding.name.clone(),
            scope: Scope::Export,
        }),
        None => Step::Nothing,
    }
}

fn export_step(lookup: &Lookup) -> Step {
    match lookup.facts.exports.get(&lookup.name) {
        None => Step::Nothing,
        Some(Target::Value(shape)) => Step::Found(Resolved::Value {
            facts: lookup.facts.clone(),
            shape: shape.clone(),
        }),
        Some(Target::Local(name)) => Step::Next(Lookup {
            facts: lookup.facts.clone(),
            name: name.clone(),
            scope: Scope::Local,
        }),
        Some(Target::Forwarded(from)) => import_step(&lookup.facts, from),
    }
}

fn local_step(lookup: &Lookup) -> Step {
    if let Some(imported) = lookup.facts.imports.get(&lookup.name) {
        return import_step(&lookup.facts, imported);
    }
    match lookup.facts.values.get(&lookup.name) {
        None => Step::Nothing,
        Some(Shape::Name(name)) => Step::Next(Lookup {
            facts: lookup.facts.clone(),
            name: name.clone(),
            scope: Scope::Local,
        }),
        Some(shape) => Step::Found(Resolved::Value {
            facts: lookup.facts.clone(),
            shape: shape.clone(),
        }),
    }
}

/// `localValue`: at most eight lookups, following aliases, imports and re-exports.
pub fn local_value(facts: &Arc<Facts>, name: &str) -> Option<Resolved> {
    let mut pending = vec![Lookup {
        facts: facts.clone(),
        name: name.to_string(),
        scope: Scope::Local,
    }];
    let mut index = 0;
    while index < pending.len() {
        let step = if pending[index].scope == Scope::Local {
            local_step(&pending[index])
        } else {
            export_step(&pending[index])
        };
        match step {
            Step::Found(found) => return Some(found),
            Step::Next(next) if pending.len() < MAX_LOOKUPS => pending.push(next),
            _ => {}
        }
        index += 1;
    }
    None
}

/// `calleeBinding`: the package export a callee names.
pub fn callee_binding(facts: &Arc<Facts>, callee: &Callee) -> Option<ImportedName> {
    match callee {
        Callee::Name(name) => match local_value(facts, name)? {
            Resolved::Package(binding) => Some(binding),
            Resolved::Value { .. } => None,
        },
        Callee::Member { owner, name } => {
            let owner = facts.imports.get(owner)?;
            let namespace = owner.name == NAMESPACE_IMPORT || owner.name == DEFAULT_EXPORT;
            namespace.then(|| ImportedName {
                source: owner.source.clone(),
                name: name.clone(),
            })
        }
        Callee::Call { .. } => None,
    }
}
