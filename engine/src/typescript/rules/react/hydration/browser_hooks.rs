//! `reach/browser-hooks.mts`: whether a hook called in a file is a browser test, following imports and re-exports of
//! project files.
use super::hook_returns::declared_verdicts;
use crate::typescript::resolve::Modules;
use crate::typescript::rules::react::module_values::{Facts, Target, facts_of};
use crate::typescript::with_parsed;
use oxc_ast::ast::Program;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

const MAX_LOOKUPS: usize = 8;
const MAX_CHARACTERS: usize = 1_000_000;

static CACHE: LazyLock<Mutex<HashMap<PathBuf, Option<Arc<Imported>>>>> = LazyLock::new(Default::default);

/// A project file read for its hooks: its facts and the verdict of each function it declares.
pub struct Imported {
    facts: Facts,
    verdicts: HashMap<String, bool>,
}

impl Imported {
    fn of(path: &str, program: &Program) -> Imported {
        Imported {
            facts: facts_of(path, program),
            verdicts: declared_verdicts(program),
        }
    }
}

struct Lookup {
    file: Arc<Imported>,
    name: String,
    exported: bool,
}

enum Next {
    Lookup(Lookup),
    Verdict(bool),
    Nothing,
}

fn read(path: &Path) -> Option<Arc<Imported>> {
    if let Some(known) = CACHE.lock().expect("lock").get(path) {
        return known.clone();
    }
    let read = std::fs::read(path)
        .ok()
        .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes));
    let found = read
        .filter(|text| text.encode_utf16().count() <= MAX_CHARACTERS)
        .map(|text| {
            let name = path.to_string_lossy();
            Arc::new(with_parsed(&name, &text, |parsed| Imported::of(&name, parsed.program)))
        });
    CACHE.lock().expect("lock").insert(path.to_path_buf(), found.clone());
    found
}

fn module_step(from: &Imported, specifier: &str, name: &str) -> Next {
    let file = Modules::shared()
        .project_file(specifier, Path::new(&from.facts.file))
        .and_then(|path| read(&path));
    file.map_or(Next::Nothing, |file| {
        Next::Lookup(Lookup {
            file,
            name: name.to_string(),
            exported: true,
        })
    })
}

fn next_lookup(lookup: &Lookup) -> Next {
    let Lookup { file, name, exported } = lookup;
    match exported.then(|| file.facts.exports.get(name)).flatten() {
        Some(Target::Forwarded(from)) => return module_step(file, &from.source, &from.name),
        Some(Target::Local(local)) => {
            return Next::Lookup(Lookup {
                file: file.clone(),
                name: local.clone(),
                exported: false,
            });
        }
        _ => {}
    }
    match (!exported).then(|| file.facts.imports.get(name)).flatten() {
        Some(imported) => module_step(file, &imported.source, &imported.name),
        None => file
            .verdicts
            .get(name)
            .map_or(Next::Nothing, |found| Next::Verdict(*found)),
    }
}

/// The facts of the linted file, ready to answer for the hooks it calls.
#[derive(Default)]
pub struct Hooks {
    current: std::cell::OnceCell<Arc<Imported>>,
    known: std::cell::RefCell<HashMap<String, bool>>,
}

impl Hooks {
    /// `isBrowserTestHook`: the function a hook name leads to returns only `typeof` checks on browser globals.
    pub fn is_browser_test(&self, name: &str, path: &str, program: &Program) -> bool {
        if let Some(known) = self.known.borrow().get(name) {
            return *known;
        }
        let current = self
            .current
            .get_or_init(|| Arc::new(Imported::of(path, program)))
            .clone();
        let found = verdict(Lookup {
            file: current,
            name: name.to_string(),
            exported: false,
        });
        self.known.borrow_mut().insert(name.to_string(), found);
        found
    }
}

fn verdict(start: Lookup) -> bool {
    let mut pending = vec![start];
    let mut at = 0;
    while at < pending.len() {
        match next_lookup(&pending[at]) {
            Next::Verdict(found) => return found,
            Next::Lookup(next) if pending.len() < MAX_LOOKUPS => pending.push(next),
            _ => {}
        }
        at += 1;
    }
    false
}
