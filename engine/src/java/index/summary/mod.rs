use crate::java::bytecode::class::ClassFile;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Role {
    Main,
    Test,
    Generated,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Call,
    Read,
    Write,
    Instantiate,
    Literal,
    Type,
    Lambda,
}

pub type Symbol = u32;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Reference {
    pub target: Symbol,
    pub from: Symbol,
    pub kind: Kind,
}

#[derive(Default)]
pub struct Names {
    text: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, Symbol>,
}

impl Names {
    pub fn intern(&mut self, name: &str) -> Symbol {
        if let Some(id) = self.ids.get(name) {
            return *id;
        }
        let id = u32::try_from(self.text.len()).expect("fewer than 2^32 names");
        let name: Arc<str> = name.into();
        self.text.push(name.clone());
        self.ids.insert(name, id);
        id
    }

    pub fn find(&self, name: &str) -> Option<Symbol> {
        self.ids.get(name).copied()
    }

    pub fn text(&self, id: Symbol) -> &str {
        &self.text[id as usize]
    }

    pub fn bytes(&self) -> usize {
        self.text.iter().map(|name| name.len() + size_of::<Arc<str>>() * 2 + size_of::<Symbol>()).sum()
    }
}

#[derive(Debug)]
pub struct Type {
    pub name: Symbol,
    pub access: u32,
    pub role: Role,
    pub source: Option<PathBuf>,
    pub supertypes: Vec<Symbol>,
    pub annotations: Vec<Symbol>,
    pub members: Vec<Member>,
    pub enclosing: Option<Symbol>,
}

#[derive(Debug)]
pub struct Member {
    pub name: Symbol,
    pub access: u32,
    pub annotations: Vec<Symbol>,
    pub constant: bool,
}

pub struct SourceSet {
    pub role: Role,
    pub classes: Vec<PathBuf>,
    pub sources: Vec<PathBuf>,
    pub generated: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Summary {
    pub names: Names,
    pub types: Vec<Type>,
    pub references: Vec<Reference>,
    pub named: HashSet<Symbol>,
    pub problems: Vec<String>,
}

mod class;
mod text;

fn files(folder: &Path) -> Vec<PathBuf> {
    let (mut found, mut pending) = (Vec::new(), vec![folder.to_path_buf()]);
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn extension(file: &Path) -> &str {
    file.extension().and_then(|extension| extension.to_str()).unwrap_or_default()
}

fn has_class(source: &Path, compiled: &HashSet<PathBuf>, file_names: &HashSet<Arc<str>>) -> bool {
    let name = source.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    match extension(source) {
        "java" => name == "package-info.java" || name == "module-info.java" || compiled.contains(source),
        "kt" | "groovy" | "scala" => file_names.contains(name),
        _ => true,
    }
}

fn source_of(class: &ClassFile, roots: &[PathBuf]) -> Option<PathBuf> {
    let file = class.source_file.as_deref()?;
    let package = class.name.rsplit_once('/').map_or("", |(package, _)| package);
    roots.iter().map(|root| root.join(package).join(file)).find(|path| path.is_file())
}

pub fn read(sets: &[SourceSet], resources: &[PathBuf], libraries: &HashSet<String>) -> Summary {
    let mut reader = class::Reader { summary: Summary::default(), libraries };
    for set in sets {
        reader.set(set);
    }
    let mut summary = reader.summary;
    summary.resources(resources);
    summary.references.sort_unstable();
    summary.references.dedup();
    summary
}

