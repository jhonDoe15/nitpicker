mod classes;
mod eval;
mod members;
pub mod packages;

pub use eval::key_name;

use super::settings::Settings;
use crate::typescript::value_flow::{Module, Project};
use oxc_ast::ast::{ArrowFunctionExpression, Class, Function, ObjectExpression};
use oxc_semantic::SymbolId;
use oxc_span::Span;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Library {
    Prisma,
    Drizzle,
    TypeOrm,
    Sequelize,
    Knex,
    Kysely,
    Mikro,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    Default,
    Named(String),
    Site(String),
}

#[derive(Clone, Debug)]
pub struct Client {
    pub library: Option<Library>,
    pub id: String,
    pub source: Source,
    pub one_connection: bool,
    pub follows_transactions: bool,
}

impl Client {
    pub fn new(library: Option<Library>, id: String) -> Rc<Client> {
        Rc::new(Client {
            library,
            id,
            source: Source::Default,
            one_connection: false,
            follows_transactions: false,
        })
    }
}

#[derive(Clone, Copy)]
pub enum Callable<'a> {
    Function(&'a Function<'a>),
    Arrow(&'a ArrowFunctionExpression<'a>),
}

#[derive(Clone)]
pub enum Thing<'a> {
    Client(Rc<Client>),
    Part(Rc<Client>),
    Repository(Source, String),
    Manager(Source),
    Runner(Source),
    Record(String),
    Model(String),
    Row(String),
    Registry(Rc<Client>),
    Instance(usize, &'a Class<'a>),
    Class(usize, &'a Class<'a>),
    Object(usize, &'a ObjectExpression<'a>),
    Namespace(usize),
    Function(usize, Callable<'a>, Option<Rc<Thing<'a>>>),
    Package(String, String),
    Unknown(String),
    Missing,
}

pub type Env<'a> = HashMap<(usize, SymbolId), Thing<'a>>;

pub struct World<'p, 'a> {
    pub project: &'p mut Project<'a>,
    pub root: PathBuf,
    pub settings: Settings,
    pub steps: usize,
    classes: HashMap<usize, Vec<&'a Class<'a>>>,
}

impl<'p, 'a> World<'p, 'a> {
    pub fn new(project: &'p mut Project<'a>, root: &Path, settings: Settings) -> World<'p, 'a> {
        World {
            project,
            root: root.to_path_buf(),
            settings,
            steps: 0,
            classes: HashMap::new(),
        }
    }

    pub fn module(&self, module: usize) -> Rc<Module<'a>> {
        self.project.modules[module].clone()
    }

    pub fn relative(&self, module: usize) -> String {
        let path = &self.project.modules[module].path;
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        relative.to_string_lossy().replace('\\', "/")
    }

    pub fn place(&self, module: usize, at: u32) -> (usize, usize) {
        let text = self.project.modules[module].text;
        let lines = crate::typescript::lines::LineTable::of(text);
        (lines.line(at) as usize, lines.column_utf16(text, at) as usize + 1)
    }

    pub fn enclosing_class(&mut self, module: usize, span: Span) -> Option<&'a Class<'a>> {
        let current = self.module(module);
        let found = self.classes.entry(module).or_insert_with(|| {
            let nodes = current.semantic.nodes().iter();
            nodes
                .filter_map(|node| match node.kind() {
                    oxc_ast::AstKind::Class(class) => Some(class),
                    _ => None,
                })
                .collect()
        });
        let around = found.iter().filter(|class| class.span.contains_inclusive(span));
        around.min_by_key(|class| class.span.size()).copied()
    }
}
