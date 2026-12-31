//! The modules that a file leads to, and what the names in them stand for.
pub mod calls;
pub mod few;
mod meaning;
mod settle;
mod typing;

use super::code::types::Type;
use super::code::{self, Export, Id, Module, Role, Symbol};
use crate::typescript::SharedFile;
use crate::typescript::resolve::{Modules, with_side_parsed};
pub use meaning::Meaning;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const MAX_LINKS: usize = 8;
/// How many steps the questions about one file may take together.
const STEPS: usize = 3_000_000;

type Read = Mutex<HashMap<PathBuf, Option<Arc<Module>>>>;

/// A type, with the module that its names belong to.
#[derive(Clone, Debug)]
pub struct Typed {
    pub module: usize,
    pub written: Type,
}

impl Typed {
    /// Text, a number, a flag or nothing.
    pub fn is_plain(&self) -> bool {
        let plain = |written: &Type| matches!(written, Type::Plain | Type::Literal | Type::Enum);
        match &self.written {
            Type::Union(parts) => parts.iter().all(plain),
            written => plain(written),
        }
    }
}

pub enum Target {
    Symbol(usize, Symbol),
    Value(usize, Id),
    Space(usize),
    Library,
}

pub struct World {
    modules: RefCell<Vec<Arc<Module>>>,
    known: RefCell<HashMap<PathBuf, Option<usize>>>,
    types: RefCell<HashMap<(usize, Id), Typed>>,
    homes: RefCell<HashMap<(usize, String), Option<(usize, String)>>>,
    steps: Cell<usize>,
}

fn side(file: &Path) -> Option<Arc<Module>> {
    static READ: OnceLock<Read> = OnceLock::new();
    let read = READ.get_or_init(Read::default);
    if let Some(known) = read.lock().expect("lock").get(file) {
        return known.clone();
    }
    let path = file.to_string_lossy().into_owned();
    let text = crate::engine::source::read_text(file);
    let found = match text {
        Some(text) => {
            let lower = || {
                with_side_parsed(&path, &text, |parsed| {
                    Arc::new(code::module(parsed, &parsed.semantic()))
                })
            };
            crate::engine::guard::file(super::COMMAND, &path, lower).ok()?
        }
        None => None,
    };
    read.lock().expect("lock").insert(file.to_path_buf(), found.clone());
    found
}

impl World {
    pub fn of(parsed: &SharedFile) -> World {
        World {
            modules: RefCell::new(vec![Arc::new(code::module(parsed, &parsed.nodes().semantic))]),
            known: RefCell::new(HashMap::from([(PathBuf::from(parsed.path), Some(0))])),
            types: RefCell::default(),
            homes: RefCell::default(),
            steps: Cell::new(0),
        }
    }

    pub fn module(&self, index: usize) -> Arc<Module> {
        self.modules.borrow()[index].clone()
    }

    /// Counts a step. Once there were too many, nothing more is said about the file.
    pub fn step(&self) -> bool {
        self.steps.set(self.steps.get() + 1);
        !self.is_spent()
    }

    pub fn is_spent(&self) -> bool {
        self.steps.get() > STEPS
    }

    fn load(&self, file: PathBuf) -> Option<usize> {
        if let Some(known) = self.known.borrow().get(&file) {
            return *known;
        }
        let found = side(&file).map(|module| {
            self.modules.borrow_mut().push(module);
            self.modules.borrow().len() - 1
        });
        self.known.borrow_mut().insert(file, found);
        found
    }

    /// What an import of `name` from `source` stands for. No name stands for the whole module.
    pub fn import(&self, from: usize, source: &str, name: Option<&str>) -> Option<Target> {
        self.imported(from, source, name, 0)
    }

    fn imported(&self, from: usize, source: &str, name: Option<&str>, links: usize) -> Option<Target> {
        let path = PathBuf::from(&self.module(from).path);
        let Some(file) = Modules::shared().followed(source, &path) else {
            return Some(Target::Library);
        };
        let module = self.load(file)?;
        match name {
            None => Some(Target::Space(module)),
            Some(name) => self.exported(module, name, links),
        }
    }

    pub fn exported(&self, module: usize, name: &str, links: usize) -> Option<Target> {
        if links > MAX_LINKS {
            return None;
        }
        let code = self.module(module);
        match code.exports.get(name) {
            Some(Export::Symbol(symbol)) => return Some(self.linked(module, *symbol, links)),
            Some(Export::Value(id)) => return Some(Target::Value(module, *id)),
            Some(Export::From(source, name)) => return self.imported(module, source, name.as_deref(), links + 1),
            None => {}
        }
        let mut stars = code.stars.iter().filter(|_| name != "default");
        stars.find_map(|source| match self.imported(module, source, Some(name), links + 1) {
            Some(Target::Library) | None => None,
            found => found,
        })
    }

    fn linked(&self, module: usize, symbol: Symbol, links: usize) -> Target {
        match &self.module(module).symbols[symbol].role {
            Role::Import(source, name) => self
                .imported(module, source, name.as_deref(), links + 1)
                .unwrap_or(Target::Symbol(module, symbol)),
            _ => Target::Symbol(module, symbol),
        }
    }

    /// The module that declares a type, and its name there.
    pub fn type_home(&self, module: usize, name: &str) -> Option<(usize, String)> {
        self.home_of_type(module, name, 0)
    }

    fn home_of_type(&self, module: usize, name: &str, links: usize) -> Option<(usize, String)> {
        let key = (module, name.to_string());
        if let Some(known) = self.homes.borrow().get(&key) {
            return known.clone();
        }
        let found = self.declaring(module, name, links);
        if found.is_some() || links == 0 {
            self.homes.borrow_mut().insert(key, found.clone());
        }
        found
    }

    fn declaring(&self, module: usize, name: &str, links: usize) -> Option<(usize, String)> {
        let code = self.module(module);
        if code.types.contains_key(name) {
            return Some((module, name.to_string()));
        }
        if links > MAX_LINKS {
            return None;
        }
        let follow = |source: &str, name: &str| {
            let file = Modules::shared().followed(source, Path::new(&code.path))?;
            self.home_of_type(self.load(file)?, name, links + 1)
        };
        if let Some((source, imported)) = code.imports.get(name) {
            return follow(source, imported.as_deref()?);
        }
        match code.exports.get(name) {
            Some(Export::From(source, Some(name))) => return follow(source, name),
            Some(Export::Symbol(symbol)) if code.symbols[*symbol].name != name => {
                return self.home_of_type(module, &code.symbols[*symbol].name, links + 1);
            }
            _ => {}
        }
        code.stars.iter().find_map(|source| follow(source, name))
    }
}
