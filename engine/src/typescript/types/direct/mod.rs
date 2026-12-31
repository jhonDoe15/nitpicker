//! The questions about nodes, types and symbols to the compiler that is linked into the engine, as plain calls. The
//! semantics follow the handlers of `tsrs_api`, which answer the same questions for a client in another process:
//! types, symbols and signatures have the same numbers, and an answer names the same nodes.
mod answers;
pub mod own;
mod questions;
mod signatures;
pub mod trees;

use super::held::Held;
use super::nodes::NodeTable;
use super::server;
use own::{Asked, Own};
use rustc_hash::FxHashMap;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use trees::{Tree, Trees};
use tsrs_api::Session;
use tsrs_api::session::SnapshotData;
use tsrs_ast::{Node, SourceFile, Symbol};
use tsrs_checker::{Checker, Signature, Type};
use tsrs_compiler::Program;
use tsrs_core::P;
use tsrs_core::context::{CheckerLifetime, Context, with_checker_lifetime};
use tsrs_project::Handle;

/// Methods that are about the project or a file as a whole. They name no type or symbol, so they stay requests.
const REQUESTS: [&str; 6] = [
    "initialize",
    "createSnapshot",
    "release",
    "getSourceFileNames",
    "getSourceFileMetadata",
    "getSourceFile",
];

/// Whether a question goes to `Direct`. Every other method does, so one it does not know fails instead of answering
/// with numbers `Direct` never saw.
pub fn answers(method: &str) -> bool {
    !REQUESTS.contains(&method) && !method.ends_with("Diagnostics")
}

/// An answer in the form a caller wants it.
pub trait Answer: DeserializeOwned + Clone + 'static {}
impl<T: DeserializeOwned + Clone + 'static> Answer for T {}

/// The symbols a session was given, by number. A symbol is described once: its names and places take longer to write
/// than most questions that lead to it take to answer.
pub type Made = FxHashMap<u64, Rc<server::Symbol>>;

/// One project of one snapshot, with everything its answers named so far by number.
pub struct Direct {
    program: &'static Program,
    /// The checker of a session that joined the program, and what keeps that program for all its sessions.
    own: Option<Box<Own>>,
    joined: Option<Arc<Held>>,
    context: Context,
    shared: Arc<Trees>,
    trees: FxHashMap<u64, Arc<Tree>>,
    by_path: FxHashMap<String, Arc<Tree>>,
    types: FxHashMap<u64, P<Type>>,
    symbols: FxHashMap<u64, P<Symbol>>,
    /// Each with the handle of its declaration: many calls resolve to one signature.
    signatures: FxHashMap<u64, (P<Signature>, Option<String>)>,
    /// Keeps the program alive. The last field, so it goes after everything that points into the program.
    _snapshot: Arc<SnapshotData>,
}

impl Direct {
    pub fn open(
        session: &Session,
        trees: Arc<Trees>,
        (snapshot, project): (u64, u64),
        joined: Option<Arc<Held>>,
    ) -> Result<Direct, String> {
        let snapshot = session.snapshot_data(snapshot).map_err(|error| error.to_string())?;
        let program = snapshot
            .get_program(Handle(project))
            .map_err(|error| error.to_string())?;
        Ok(Direct {
            program,
            own: joined.as_ref().map(|_| Box::new(Own::of(program))),
            joined,
            context: with_checker_lifetime(&Context::background(), CheckerLifetime::API),
            shared: trees,
            trees: FxHashMap::default(),
            by_path: FxHashMap::default(),
            types: FxHashMap::default(),
            symbols: FxHashMap::default(),
            signatures: FxHashMap::default(),
            _snapshot: snapshot,
        })
    }

    fn checker(&mut self) -> Asked {
        Asked::of(self.own.take(), self.program, &self.context)
    }

    /// Asks the checker for an answer. A panic becomes an error.
    fn asked<T>(&mut self, ask: impl FnOnce(&mut Direct, &mut Checker) -> Result<T, String>) -> Result<T, String> {
        let mut checker = self.checker();
        let answered = catch_unwind(AssertUnwindSafe(|| ask(self, &mut checker)));
        self.own = checker.done();
        answered.unwrap_or_else(|panic| Err(panicked(&*panic)))
    }

    /// The answers to many questions of one method, in their order.
    pub fn answer<T: Answer>(&mut self, method: &str, questions: &[Value]) -> Result<Vec<T>, String> {
        self.asked(|direct, checker| {
            let answers = questions
                .iter()
                .map(|question| direct.answered(checker, method, question));
            answers.collect()
        })
    }

    /// Lends the program and its checker to rules that are written against them, so they share the types it computed.
    pub fn lent<T>(&mut self, work: impl FnOnce(&'static Program, &mut Checker) -> T) -> Result<T, String> {
        self.asked(|direct, checker| Ok(work(direct.program, checker)))
    }

    fn answered<T: Answer>(&mut self, checker: &mut Checker, method: &str, question: &Value) -> Result<T, String> {
        let found = self.found(checker, method, question)?;
        self.delivered(checker, found)
    }

    /// `getTypeAtLocation` of nodes of one file, by their numbers in its table.
    pub fn types_of_nodes(&mut self, path: &str, nodes: &[u32]) -> Result<Vec<Option<server::Type>>, String> {
        self.about_nodes(path, nodes, |direct, checker, node| {
            let kind = checker.get_type_at_location(node);
            direct.kind(checker, kind).map(Some)
        })
    }

    /// `getSymbolAtLocation` of nodes of one file, by their numbers in its table.
    pub fn symbols_of_nodes(
        &mut self,
        path: &str,
        nodes: &[u32],
        made: &mut Made,
    ) -> Result<Vec<Option<Rc<server::Symbol>>>, String> {
        self.about_nodes(path, nodes, |direct, checker, node| {
            let symbol = checker.get_symbol_at_location_exported(node);
            symbol.map(|symbol| direct.made_symbol(symbol, made)).transpose()
        })
    }

    fn about_nodes<T>(
        &mut self,
        path: &str,
        nodes: &[u32],
        mut ask: impl FnMut(&mut Direct, &mut Checker, P<Node>) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        let tree = self.tree_at(path)?;
        self.asked(|direct, checker| {
            let found = nodes.iter().map(|index| {
                let node = tree.node(*index);
                let node = node.ok_or_else(|| format!("{path} has no node {index}"))?;
                ask(direct, checker, node)
            });
            found.collect()
        })
    }

    /// `getAliasedSymbol` of symbols by their numbers.
    pub fn aliased_symbols(
        &mut self,
        symbols: &[u64],
        made: &mut Made,
    ) -> Result<Vec<Option<Rc<server::Symbol>>>, String> {
        self.asked(|direct, checker| {
            let found = symbols.iter().map(|id| {
                let symbol = direct.symbols.get(id).copied();
                let symbol = symbol.ok_or_else(|| format!("symbol {id} was never named in an answer"))?;
                direct.made_symbol(checker.get_aliased_symbol(symbol), made).map(Some)
            });
            found.collect()
        })
    }

    /// The table of a file of the program.
    pub fn table(&mut self, path: &str) -> Result<Arc<NodeTable>, String> {
        let tree = self.tree_at(path)?;
        self.shared.table(&tree)
    }

    fn tree_at(&mut self, path: &str) -> Result<Arc<Tree>, String> {
        if let Some(tree) = self.by_path.get(path) {
            return Ok(Arc::clone(tree));
        }
        let file = self
            .program
            .get_source_file(path)
            .ok_or("the file is not in the program")?;
        let tree = self.tree(file);
        self.by_path.insert(path.to_string(), Arc::clone(&tree));
        Ok(tree)
    }

    fn tree(&mut self, file: P<SourceFile>) -> Arc<Tree> {
        let id = tsrs_ast::get_node_id(file.as_node()).0;
        let shared = &self.shared;
        Arc::clone(self.trees.entry(id).or_insert_with(|| shared.of(file)))
    }

    fn handle(&mut self, node: P<Node>) -> Result<String, String> {
        let file = tsrs_ast::get_source_file_of_node(node).ok_or("a node has no source file")?;
        Ok(self.tree(file).handle(node))
    }

    /// The node a handle names, in the long form of answers or the short one of requests.
    fn node(&mut self, handle: &str) -> Result<P<Node>, String> {
        let unknown = || format!("node handle {handle} could not be resolved");
        let (index, rest) = handle.split_once('.').ok_or_else(unknown)?;
        let (_, rest) = rest.split_once('#').ok_or_else(unknown)?;
        let id = rest.split_once('.').map_or(rest, |(id, _)| id);
        let (index, id) = index.parse().ok().zip(id.parse().ok()).ok_or_else(unknown)?;
        if let Some(tree) = self.trees.get(&id) {
            return tree.node(index).ok_or_else(unknown);
        }
        let file = self
            .program
            .get_source_file_by_node_id(tsrs_ast::NodeId(id))
            .ok_or_else(unknown)?;
        self.tree(file).node(index).ok_or_else(unknown)
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        if let (Some(own), Some(joined)) = (self.own.take(), &self.joined)
            && own.is_needed_by_program()
        {
            joined.park(own);
        }
    }
}

fn panicked(panic: &(dyn std::any::Any + Send)) -> String {
    let text = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied());
    format!("panic: {}", text.unwrap_or("unknown"))
}
