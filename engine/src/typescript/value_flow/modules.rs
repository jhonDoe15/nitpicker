use super::module::{Export, Module};
use super::shape::Value;
use crate::typescript::{ParsedFile, resolve::Modules, resolve::with_side_parsed};
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Project<'a> {
    allocator: &'a Allocator,
    pub modules: Vec<Rc<Module<'a>>>,
    known: HashMap<PathBuf, Option<usize>>,
}

pub enum Exported<'a> {
    Here(usize, String),
    Package(Value<'a>),
}

impl<'a> Project<'a> {
    pub(super) fn new(allocator: &'a Allocator) -> Project<'a> {
        Project {
            allocator,
            modules: Vec::new(),
            known: HashMap::new(),
        }
    }

    pub fn load(&mut self, path: &Path) -> Option<usize> {
        if let Some(known) = self.known.get(path) {
            return *known;
        }
        let found = self.read(path).map(|module| {
            self.modules.push(Rc::new(module));
            self.modules.len() - 1
        });
        self.known.insert(path.to_path_buf(), found);
        found
    }

    fn read(&self, path: &Path) -> Option<Module<'a>> {
        let text = crate::engine::source::read_text(path)?;
        let name = path.to_string_lossy().into_owned();
        let kind = with_side_parsed(&name, &text, |parsed: &ParsedFile| {
            (!parsed.panicked).then_some(parsed.source_type)
        })
        .flatten()?;
        let text: &'a str = self.allocator.alloc_str(&text);
        let program: &'a Program<'a> = self
            .allocator
            .alloc(Parser::new(self.allocator, text, kind).parse().program);
        let semantic = SemanticBuilder::new().with_build_nodes(true).build(program).semantic;
        let mut module = Module {
            path: path.to_path_buf(),
            text,
            program,
            semantic,
            imports: HashMap::new(),
            tops: HashMap::new(),
            exports: HashMap::new(),
            stars: Vec::new(),
        };
        program.body.iter().for_each(|statement| module.statement(statement));
        Some(module)
    }

    pub fn follow(&mut self, from: usize, source: &str) -> Option<usize> {
        let path = self.modules[from].path.clone();
        let found = Modules::shared().followed(source, &path)?;
        self.load(&found)
    }

    pub fn exported(&mut self, from: usize, source: &str, name: Option<&str>) -> Exported<'a> {
        let package = |name: Option<&str>| Exported::Package(Value::foreign(source, name.unwrap_or("*")));
        let Some(found) = self.follow(from, source) else {
            return package(name);
        };
        let Some(name) = name else {
            return Exported::Here(found, "*".to_string());
        };
        self.find(found, name, 0).unwrap_or_else(|| package(Some(name)))
    }

    pub fn find(&mut self, module: usize, name: &str, depth: usize) -> Option<Exported<'a>> {
        if depth > 8 {
            return None;
        }
        let current = self.modules[module].clone();
        match current.exports.get(name) {
            Some(Export::Local(local)) => match current.imports.get(local) {
                Some(import) => self.through(module, &import.source, import.name.as_deref(), depth),
                None => Some(Exported::Here(module, local.clone())),
            },
            Some(Export::From(source, imported)) => self.through(module, source, imported.as_deref(), depth),
            None => current
                .stars
                .iter()
                .find_map(|source| self.through(module, source, Some(name), depth)),
        }
    }

    fn through(&mut self, module: usize, source: &str, name: Option<&str>, depth: usize) -> Option<Exported<'a>> {
        let found = self.follow(module, source)?;
        match name {
            Some(name) => self.find(found, name, depth + 1),
            None => Some(Exported::Here(found, "*".to_string())),
        }
    }
}
