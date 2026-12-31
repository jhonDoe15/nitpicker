mod classes;
mod eval;
mod injected;
mod members;
pub mod packages;

pub use crate::typescript::value_flow::Function as Callable;
pub use classes::Members;

use super::settings::Settings;
use crate::typescript::lines::LineTable;
use crate::typescript::value_flow::{Module, Project};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingIdentifier, Class, ObjectExpression};
use oxc_semantic::{ScopeId, SymbolId};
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

pub fn first_binding<'a>(function: Callable<'a>) -> Option<&'a BindingIdentifier<'a>> {
    let first = function.parameters().items.first();
    first.and_then(|parameter| parameter.pattern.get_binding_identifier())
}

pub type Env<'a> = HashMap<(usize, SymbolId), Thing<'a>>;

pub type Indexed<'a> = Rc<Vec<(u32, ScopeId, AstKind<'a>)>>;

#[derive(Clone, Copy)]
pub struct At<'e, 'a> {
    pub module: usize,
    pub env: &'e Env<'a>,
    pub depth: usize,
}

impl<'e, 'a> At<'e, 'a> {
    pub fn new(module: usize, env: &'e Env<'a>) -> At<'e, 'a> {
        At { module, env, depth: 0 }
    }

    pub fn deeper(self) -> At<'e, 'a> {
        At {
            depth: self.depth + 1,
            ..self
        }
    }

    pub fn within(self, module: usize) -> At<'e, 'a> {
        At { module, ..self }
    }
}

pub struct World<'p, 'a> {
    pub project: &'p mut Project<'a>,
    pub root: PathBuf,
    pub settings: Settings,
    pub steps: usize,
    classes: HashMap<usize, Vec<&'a Class<'a>>>,
    lines: HashMap<usize, Rc<LineTable>>,
    looks_up: HashMap<usize, bool>,
    pub nodes: HashMap<usize, Indexed<'a>>,
    pub model_owners: HashMap<String, String>,
}

impl<'p, 'a> World<'p, 'a> {
    pub fn new(project: &'p mut Project<'a>, root: &Path, settings: Settings) -> World<'p, 'a> {
        World {
            project,
            root: root.to_path_buf(),
            settings,
            steps: 0,
            classes: HashMap::new(),
            lines: HashMap::new(),
            looks_up: HashMap::new(),
            nodes: HashMap::new(),
            model_owners: HashMap::new(),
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

    pub fn looks_up(&mut self, module: usize) -> bool {
        let text = self.project.modules[module].text;
        *self
            .looks_up
            .entry(module)
            .or_insert_with(|| text.contains("AsyncLocalStorage"))
    }

    pub fn place(&mut self, module: usize, at: u32) -> (usize, usize) {
        let text = self.project.modules[module].text;
        let lines = self.lines.entry(module).or_insert_with(|| Rc::new(LineTable::of(text)));
        (lines.line(at) as usize, lines.column_utf16(text, at) as usize + 1)
    }

    pub fn enclosing_class(&mut self, module: usize, span: Span) -> Option<&'a Class<'a>> {
        let current = self.module(module);
        let found = self.classes.entry(module).or_insert_with(|| {
            let nodes = current.semantic.nodes().iter();
            nodes
                .filter_map(|node| match node.kind() {
                    AstKind::Class(class) => Some(class),
                    _ => None,
                })
                .collect()
        });
        let around = found.iter().filter(|class| class.span.contains_inclusive(span));
        around.min_by_key(|class| class.span.size()).copied()
    }
}
