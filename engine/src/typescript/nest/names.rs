//! The names a file imports and exports, and the declaration a name stands for, through imports and the files that
//! pass names on.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::Modules;
use crate::typescript::structure::reuse::modules;
use oxc_ast::ast::{BindingPattern, Declaration, ExportDefaultDeclarationKind, Statement};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Imported {
    pub source: String,
    pub name: String,
    /// Nothing of the import is left in the compiled code.
    pub is_type: bool,
}

#[derive(Default)]
pub struct Links {
    pub imports: HashMap<String, Imported>,
    /// Exported name to the name in this file, whatever it stands for.
    pub exports: HashMap<String, String>,
    pub passed_on: HashMap<String, Imported>,
    pub stars: Vec<String>,
}

fn declared(declaration: &Declaration) -> Option<String> {
    match declaration {
        Declaration::ClassDeclaration(class) => class.id.as_ref().map(|name| name.name.to_string()),
        Declaration::FunctionDeclaration(function) => function.id.as_ref().map(|name| name.name.to_string()),
        Declaration::TSInterfaceDeclaration(interface) => Some(interface.id.name.to_string()),
        Declaration::TSTypeAliasDeclaration(alias) => Some(alias.id.name.to_string()),
        Declaration::TSEnumDeclaration(list) => Some(list.id.name.to_string()),
        Declaration::VariableDeclaration(variable) => match &variable.declarations.first()?.id {
            BindingPattern::BindingIdentifier(name) => Some(name.name.to_string()),
            _ => None,
        },
        _ => None,
    }
}

impl Links {
    pub fn of(parsed: &ParsedFile) -> Links {
        let mut links = Links::default();
        for import in modules::imports(parsed) {
            let imported = |name: &str, is_type: bool| Imported {
                source: import.specifier.clone(),
                name: name.to_string(),
                is_type,
            };
            if let Some(local) = &import.default_name {
                links
                    .imports
                    .insert(local.clone(), imported("default", import.type_only));
            }
            if let Some(local) = &import.namespace_name {
                links.imports.insert(local.clone(), imported("*", import.type_only));
            }
            for named in &import.named {
                links
                    .imports
                    .insert(named.local.clone(), imported(&named.imported, named.type_only));
            }
        }
        let exports = modules::exports(parsed);
        links
            .exports
            .extend(exports.locals.into_iter().map(|one| (one.exported, one.local)));
        for passed in exports.reexports {
            if passed.star {
                links.stars.push(passed.specifier);
                continue;
            }
            for name in passed.names {
                let source = passed.specifier.clone();
                links.passed_on.insert(
                    name.exported,
                    Imported {
                        source,
                        name: name.imported,
                        is_type: false,
                    },
                );
            }
        }
        for statement in &parsed.program.body {
            links.declaration(statement);
        }
        links
    }

    fn declaration(&mut self, statement: &Statement) {
        match statement {
            Statement::ExportDeclaration(export) => {
                self.exports
                    .extend(declared(&export.declaration).map(|name| (name.clone(), name)));
            }
            Statement::ExportDefaultDeclaration(export) => {
                let id = match &export.declaration {
                    ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => function.id.as_ref(),
                    _ => None,
                };
                self.exports
                    .extend(id.map(|name| ("default".to_string(), name.name.to_string())));
            }
            Statement::ExportFromDeclaration(export) => {
                for specifier in &export.specifiers {
                    if export.export_kind.is_type() || specifier.export_kind.is_type() {
                        self.passed_on.remove(specifier.exported.name().as_str());
                    }
                }
            }
            _ => {}
        }
    }
}

/// One file as far as a rule reads it.
pub trait Source: Sized {
    fn read(path: &Path, text: &str) -> Option<Self>;
    fn path(&self) -> &Path;
    fn links(&self) -> &Links;
    /// Whether the file itself declares what a rule looks for under `name`.
    fn declares(&self, name: &str) -> bool;
}

/// The files that were read, each once.
pub struct Files<T> {
    known: RefCell<HashMap<PathBuf, Option<Rc<T>>>>,
    unread: RefCell<BTreeSet<PathBuf>>,
}

impl<T> Default for Files<T> {
    fn default() -> Self {
        Files {
            known: RefCell::default(),
            unread: RefCell::default(),
        }
    }
}

impl<T: Source> Files<T> {
    pub fn keep(&self, file: Rc<T>) {
        self.known.borrow_mut().insert(file.path().to_path_buf(), Some(file));
    }

    /// The files that were needed and could not be read.
    pub fn unread(&self) -> BTreeSet<PathBuf> {
        self.unread.borrow().clone()
    }

    pub fn file(&self, path: &Path) -> Option<Rc<T>> {
        if let Some(known) = self.known.borrow().get(path) {
            return known.clone();
        }
        let read = crate::engine::source::read_text(path)
            .and_then(|text| T::read(path, &text))
            .map(Rc::new);
        if read.is_none() {
            self.unread.borrow_mut().insert(path.to_path_buf());
        }
        self.known.borrow_mut().insert(path.to_path_buf(), read.clone());
        read
    }

    /// The file that declares what `name` stands for where it is written in `file`, and its name there.
    pub fn declaration(&self, file: &Rc<T>, name: &str) -> Option<(Rc<T>, String)> {
        self.named(file, name, &mut HashSet::new())
    }

    /// `seen` holds what was asked before: files may pass names on in circles.
    fn named(&self, file: &Rc<T>, name: &str, seen: &mut HashSet<(PathBuf, String)>) -> Option<(Rc<T>, String)> {
        if file.declares(name) {
            return Some((file.clone(), name.to_string()));
        }
        let imported = file.links().imports.get(name)?;
        let target = Modules::shared().followed(&imported.source, file.path())?;
        self.exported(&target, &imported.name, seen)
    }

    fn exported(&self, path: &Path, name: &str, seen: &mut HashSet<(PathBuf, String)>) -> Option<(Rc<T>, String)> {
        if !seen.insert((path.to_path_buf(), name.to_string())) {
            return None;
        }
        let file = self.file(path)?;
        if let Some(local) = file.links().exports.get(name) {
            return self.named(&file, local, seen);
        }
        if let Some(passed) = file.links().passed_on.get(name) {
            let target = Modules::shared().followed(&passed.source, path)?;
            return self.exported(&target, &passed.name, seen);
        }
        let stars = file.links().stars.iter().filter(|_| name != "default");
        let targets: Vec<PathBuf> = stars
            .filter_map(|source| Modules::shared().followed(source, path))
            .collect();
        targets
            .into_iter()
            .find_map(|target| self.exported(&target, name, seen))
    }
}
