//! `classes/ClassIndex.java`: the classes one module's analysis sees. The module's own classes and those of its
//! in-build dependencies are held whole ("project" classes; the dependency ones are "external": analysed, never
//! reported); every other class is read through the module's class path, without its code. A dependency class
//! that a module of the same run compiled is "imported": its summaries come from that module's analysis.
use super::path::ClassPath;
use super::store::Loaded;
use crate::java::bytecode::class::ClassFile;
use crate::java::effects::kinds::imports::Exported;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

pub const ACC_PUBLIC: u32 = 0x0001;
pub const ACC_PRIVATE: u32 = 0x0002;
pub const ACC_FINAL: u32 = 0x0010;
pub const ACC_SYNCHRONIZED: u32 = 0x0020;
pub const ACC_BRIDGE: u32 = 0x0040;
pub const ACC_INTERFACE: u32 = 0x0200;
pub const ACC_ABSTRACT: u32 = 0x0400;
pub const ACC_SYNTHETIC: u32 = 0x1000;

/// `ClassIndex.Header`: `Missing` is the header of a class the class path does not have or ASM cannot read.
#[derive(Clone)]
pub enum Header {
    Missing,
    Project(Arc<Loaded>),
    Library(Arc<ClassFile>),
}

impl Header {
    pub fn class(&self) -> Option<&ClassFile> {
        match self {
            Header::Missing => None,
            Header::Project(loaded) => Some(&loaded.class),
            Header::Library(class) => Some(class),
        }
    }

    pub fn is_interface(&self) -> bool {
        self.class().is_some_and(|class| class.access & ACC_INTERFACE != 0)
    }

    pub fn annotated(&self, desc: &str) -> bool {
        let Some(class) = self.class() else { return false };
        class
            .visible_annotations
            .iter()
            .chain(&class.invisible_annotations)
            .any(|annotation| &*annotation.desc == desc)
    }

    /// `ClassIndex.parents`: the superclass, then the interfaces.
    fn parents(&self) -> Vec<Arc<str>> {
        let Some(class) = self.class() else { return Vec::new() };
        class.super_name.iter().chain(&class.interfaces).cloned().collect()
    }
}

/// A `LinkedHashSet` of type names.
#[derive(Default)]
pub struct Ancestors {
    pub order: Vec<Arc<str>>,
    names: FxHashSet<Arc<str>>,
}

impl Ancestors {
    fn add(&mut self, name: &Arc<str>) -> bool {
        let added = self.names.insert(name.clone());
        if added {
            self.order.push(name.clone());
        }
        added
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

/// Java's `String.compareTo`: by UTF-16 code units, the order of the `TreeMap` the pass keeps its classes in.
fn java_order(first: &str, second: &str) -> std::cmp::Ordering {
    if first.is_ascii() && second.is_ascii() {
        return first.cmp(second);
    }
    first.encode_utf16().cmp(second.encode_utf16())
}

pub struct ClassIndex {
    project: FxHashMap<Arc<str>, Arc<Loaded>>,
    ordered: OnceCell<Vec<Arc<Loaded>>>,
    external: FxHashSet<Arc<str>>,
    imported: FxHashMap<Arc<str>, Arc<Exported>>,
    headers: RefCell<FxHashMap<String, Header>>,
    ancestors: RefCell<FxHashMap<String, Rc<Ancestors>>>,
    libraries: RefCell<FxHashMap<String, Arc<ClassFile>>>,
    implementors: OnceCell<FxHashMap<Arc<str>, Vec<Arc<Loaded>>>>,
    unreadable: Cell<u32>,
    class_path: ClassPath,
}

impl ClassIndex {
    pub fn new(class_path: ClassPath) -> ClassIndex {
        ClassIndex {
            project: FxHashMap::default(),
            ordered: OnceCell::new(),
            external: FxHashSet::default(),
            imported: FxHashMap::default(),
            headers: RefCell::default(),
            ancestors: RefCell::default(),
            libraries: RefCell::default(),
            implementors: OnceCell::new(),
            unreadable: Cell::new(0),
            class_path,
        }
    }

    /// `addProject`: a later class of the same name replaces the earlier one.
    pub fn add_project(&mut self, loaded: Arc<Loaded>) {
        let name = loaded.class.name.clone();
        self.headers
            .get_mut()
            .insert(name.to_string(), Header::Project(loaded.clone()));
        self.project.insert(name, loaded);
    }

    /// `addExternal`: a dependency class never replaces a class that is already there. `home` is what the module
    /// that compiled the class found out about it, when a module of this run did.
    pub fn add_external(&mut self, loaded: Arc<Loaded>, home: Option<&Arc<Exported>>) {
        if !self.project.contains_key(&loaded.class.name) {
            self.external.insert(loaded.class.name.clone());
            if let Some(home) = home {
                self.imported.insert(loaded.class.name.clone(), home.clone());
            }
            self.add_project(loaded);
        }
    }

    /// The analysis of the module that compiled a dependency class.
    pub fn imported(&self, name: &str) -> Option<&Arc<Exported>> {
        self.imported.get(name)
    }

    pub fn is_external(&self, name: &str) -> bool {
        self.external.contains(name)
    }

    /// The project classes in name order.
    pub fn project_classes(&self) -> &[Arc<Loaded>] {
        self.ordered.get_or_init(|| {
            let mut classes: Vec<Arc<Loaded>> = self.project.values().cloned().collect();
            classes.sort_by(|first, second| java_order(&first.class.name, &second.class.name));
            classes
        })
    }

    pub fn node(&self, name: &str) -> Option<&Arc<Loaded>> {
        self.project.get(name)
    }

    pub fn is_project(&self, name: &str) -> bool {
        self.project.contains_key(name)
    }

    fn read(&self, name: &str) -> Option<Arc<ClassFile>> {
        let class = self.class_path.store().header(&self.class_path.find(name)?)?;
        if class.is_none() {
            self.unreadable.set(self.unreadable.get() + 1);
        }
        class
    }

    /// The manifest of the library jar that has the class.
    pub fn manifest(&self, name: &str) -> Option<String> {
        self.class_path.manifest(name)
    }

    pub fn header(&self, name: &str) -> Header {
        if let Some(known) = self.headers.borrow().get(name) {
            return known.clone();
        }
        let header = self.read(name).map_or(Header::Missing, Header::Library);
        self.headers.borrow_mut().insert(name.to_string(), header.clone());
        header
    }

    pub fn is_subtype(&self, kind: &str, target: &str) -> bool {
        kind == target || self.ancestors(kind).contains(target)
    }

    pub fn is_subtype_of_any(&self, kind: &str, targets: &[&str]) -> bool {
        targets.iter().any(|target| self.is_subtype(kind, target))
    }

    pub fn lineage(&self, name: &str) -> Vec<String> {
        let ancestors = self.ancestors(name);
        std::iter::once(name.to_string())
            .chain(ancestors.order.iter().map(ToString::to_string))
            .collect()
    }

    pub fn ancestors(&self, kind: &str) -> Rc<Ancestors> {
        if let Some(known) = self.ancestors.borrow().get(kind) {
            return known.clone();
        }
        let mut found = Ancestors::default();
        let mut queue: VecDeque<Arc<str>> = VecDeque::from([Arc::from(kind)]);
        while found.order.len() < 400 {
            let Some(next) = queue.pop_front() else { break };
            for parent in self.header(&next).parents() {
                if found.add(&parent) {
                    queue.push_back(parent);
                }
            }
        }
        let found = Rc::new(found);
        self.ancestors.borrow_mut().insert(kind.to_string(), found.clone());
        found
    }

    pub fn annotated(&self, kind: &str, annotation: &str) -> bool {
        self.header(kind).annotated(annotation)
    }

    /// The concrete project classes below a type, in name order.
    pub fn implementations(&self, kind: &str) -> &[Arc<Loaded>] {
        let all = self.implementors.get_or_init(|| {
            let mut found: FxHashMap<Arc<str>, Vec<Arc<Loaded>>> = FxHashMap::default();
            for loaded in self.project_classes() {
                if loaded.class.access & (ACC_INTERFACE | ACC_ABSTRACT) != 0 {
                    continue;
                }
                for parent in &self.ancestors(&loaded.class.name).order {
                    found.entry(parent.clone()).or_default().push(loaded.clone());
                }
            }
            found
        });
        all.get(kind).map_or(&[], Vec::as_slice)
    }

    /// `library`: a class with its members; a class the path cannot give is asked for again each time.
    pub fn library(&self, name: &str) -> Option<Header> {
        if let Some(loaded) = self.project.get(name) {
            return Some(Header::Project(loaded.clone()));
        }
        if let Some(known) = self.libraries.borrow().get(name) {
            return Some(Header::Library(known.clone()));
        }
        let class = self.read(name)?;
        self.libraries.borrow_mut().insert(name.to_string(), class.clone());
        Some(Header::Library(class))
    }

    /// How many supertypes outside the project the class path lacks, and how many there are.
    pub fn supertype_coverage(&self) -> (usize, usize) {
        let mut wanted = Ancestors::default();
        for loaded in self.project_classes() {
            for parent in Header::Project(loaded.clone()).parents() {
                if !self.project.contains_key(&parent) && &*parent != "java/lang/Object" {
                    wanted.add(&parent);
                }
            }
        }
        let missing = wanted
            .order
            .iter()
            .filter(|parent| matches!(self.header(parent), Header::Missing))
            .count();
        (missing, wanted.order.len())
    }

    pub fn unreadable(&self) -> u32 {
        self.unreadable.get()
    }

    /// The position of the method a project class declares with this name and descriptor.
    pub fn declared(&self, owner: &str, name: &str, desc: &str) -> Option<(Arc<Loaded>, usize)> {
        let loaded = self.project.get(owner)?;
        let at = loaded
            .class
            .methods
            .iter()
            .position(|method| &*method.name == name && &*method.desc == desc)?;
        Some((loaded.clone(), at))
    }
}
