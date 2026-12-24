//! Finds the class a name stands for, through imports and the files that pass names on, and gathers the fields it has
//! with those it takes over from other classes.
use super::facts::{Base, Decorator, Field, FileFacts, RequestClass};
use super::signs::is_harmless;
use crate::typescript::resolve::Modules;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MAX_BASES: usize = 12;

type Key = (PathBuf, String);

pub struct Lookup {
    pub bound: Vec<Rc<FileFacts>>,
    files: RefCell<HashMap<PathBuf, Option<Rc<FileFacts>>>>,
    known: RefCell<HashMap<Key, Option<Found>>>,
    unread: RefCell<BTreeSet<PathBuf>>,
}

/// A class and the file it stands in.
#[derive(Clone)]
pub struct Found {
    pub file: Rc<FileFacts>,
    name: String,
}

impl Found {
    pub fn class(&self) -> &RequestClass {
        &self.file.classes[&self.name]
    }
    pub fn key(&self) -> Key {
        (self.file.path.clone(), self.name.clone())
    }
}

/// A class with those it takes fields from, nearest first.
pub struct Shape {
    pub sources: Vec<Source>,
    /// One of them may have rules that cannot be read here.
    pub is_open: bool,
}

pub struct Source {
    pub found: Found,
    picked: Vec<Vec<String>>,
    omitted: Vec<String>,
}

/// A field as a class has it: declared here or in a class it takes fields from, with the decorators of all of them.
pub struct Whole<'f> {
    pub file: &'f Rc<FileFacts>,
    pub field: &'f Field,
    pub decorators: Vec<&'f Decorator>,
    pub is_schema: bool,
}

impl Source {
    fn passes(&self, field: &str) -> bool {
        !self.omitted.iter().any(|name| name == field)
            && self.picked.iter().all(|keys| keys.iter().any(|name| name == field))
    }

    fn of(base: &Base, taker: &Source, found: Found) -> Source {
        let picked = taker.picked.iter().chain(&base.picked).cloned().collect();
        let omitted = taker.omitted.iter().chain(&base.omitted).cloned().collect();
        Source { found, picked, omitted }
    }
}

impl Shape {
    /// Every field of the class. A field that is declared again keeps the decorators of the first declaration too.
    pub fn fields(&self) -> Vec<Whole<'_>> {
        let mut whole: Vec<Whole> = Vec::new();
        for source in &self.sources {
            let class = source.found.class();
            for field in class.fields.iter().filter(|field| source.passes(&field.name)) {
                match whole.iter_mut().find(|one| one.field.name == field.name) {
                    Some(one) => one.decorators.extend(&field.decorators),
                    None => whole.push(Whole {
                        file: &source.found.file,
                        field,
                        decorators: field.decorators.iter().collect(),
                        is_schema: class.is_schema,
                    }),
                }
            }
        }
        whole
    }
}

impl Lookup {
    pub fn new(bound: Vec<FileFacts>) -> Lookup {
        let bound: Vec<Rc<FileFacts>> = bound.into_iter().map(Rc::new).collect();
        let files = bound.iter().map(|facts| (facts.path.clone(), Some(facts.clone()))).collect();
        Lookup { bound, files: RefCell::new(files), known: RefCell::default(), unread: RefCell::default() }
    }

    pub fn unread(&self) -> BTreeSet<PathBuf> {
        self.unread.borrow().clone()
    }

    fn file(&self, path: &Path) -> Option<Rc<FileFacts>> {
        if let Some(known) = self.files.borrow().get(path) {
            return known.clone();
        }
        let read = crate::engine::source::read_text(path).and_then(|text| FileFacts::read(path, &text)).map(Rc::new);
        if read.is_none() {
            self.unread.borrow_mut().insert(path.to_path_buf());
        }
        self.files.borrow_mut().insert(path.to_path_buf(), read.clone());
        read
    }

    /// The class `name` stands for where it is written in `file`.
    pub fn class(&self, file: &Rc<FileFacts>, name: &str) -> Option<Found> {
        let key = (file.path.clone(), name.to_string());
        if let Some(known) = self.known.borrow().get(&key) {
            return known.clone();
        }
        let found = self.named(file, name, &mut HashSet::new());
        self.known.borrow_mut().insert(key, found.clone());
        found
    }

    fn named(&self, file: &Rc<FileFacts>, name: &str, seen: &mut HashSet<Key>) -> Option<Found> {
        if file.classes.contains_key(name) {
            return Some(Found { file: file.clone(), name: name.to_string() });
        }
        let imported = file.links.imports.get(name)?;
        let target = Modules::shared().followed(&imported.source, &file.path)?;
        self.exported(&target, &imported.name, seen)
    }

    /// The class a file exports under `name`. `seen` holds what was asked before: files may pass names on in circles.
    fn exported(&self, path: &Path, name: &str, seen: &mut HashSet<Key>) -> Option<Found> {
        if !seen.insert((path.to_path_buf(), name.to_string())) {
            return None;
        }
        let file = self.file(path)?;
        if let Some(local) = file.links.exports.get(name) {
            return self.named(&file, local, seen);
        }
        if let Some(passed) = file.links.passed_on.get(name) {
            let target = Modules::shared().followed(&passed.source, path)?;
            return self.exported(&target, &passed.name, seen);
        }
        let stars = file.links.stars.iter().filter(|_| name != "default");
        let targets: Vec<PathBuf> = stars.filter_map(|source| Modules::shared().followed(source, path)).collect();
        targets.into_iter().find_map(|target| self.exported(&target, name, seen))
    }

    pub fn shape(&self, found: &Found) -> Shape {
        let start = Source { found: found.clone(), picked: Vec::new(), omitted: Vec::new() };
        let mut shape = Shape { sources: vec![start], is_open: false };
        let mut index = 0;
        while index < shape.sources.len() {
            let taker = &shape.sources[index];
            let class = taker.found.class();
            let bases: Vec<Option<Source>> = class
                .bases
                .iter()
                .map(|base| Some(Source::of(base, taker, self.class(&taker.found.file, &base.name)?)))
                .collect();
            shape.is_open |= class.is_open || bases.iter().any(Option::is_none) || index >= MAX_BASES;
            if index < MAX_BASES {
                shape.sources.extend(bases.into_iter().flatten());
            }
            index += 1;
        }
        shape
    }

    /// Whether a decorator of the project's own, or of a package, may put a pipe on the handler it stands on.
    pub fn may_pipe(&self, file: &FileFacts, wrapper: &str) -> bool {
        let Some(imported) = file.links.imports.get(wrapper) else { return true };
        match Modules::shared().followed(&imported.source, &file.path) {
            Some(target) => self.names_pipe(target),
            None => !is_harmless(&imported.source),
        }
    }

    fn names_pipe(&self, start: PathBuf) -> bool {
        let mut open = vec![start];
        let mut seen = HashSet::new();
        while let Some(path) = open.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(file) = self.file(&path) else { return true };
            if file.names_pipe {
                return true;
            }
            let sources = file.links.stars.iter().chain(file.links.passed_on.values().map(|passed| &passed.source));
            open.extend(sources.filter_map(|source| Modules::shared().followed(source, &path)));
        }
        false
    }
}
