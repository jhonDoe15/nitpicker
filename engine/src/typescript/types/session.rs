//! One server and one loaded project for a whole engine run. Every typed check asks through the same session,
//! so the program is loaded once, each type is computed once, and answers that several checks need are kept.
pub mod seat;
mod signatures;

use super::ahead::likely_nodes;
use super::compiler;
use super::direct::{Answer, Made};
use super::forgotten::is_forgotten;
use super::kept_types::Kept;
use super::nodes::{NodeTable, parse_handle};
use super::server::{Project, Server, Symbol, Type};
use crate::typescript::typed::sources::is_declaration_file;
use rustc_hash::FxHashMap;
use serde::Serialize;
use std::any::{Any, TypeId};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

/// Types of nodes, and answers to other questions, kept between files before they are forgotten.
const KEPT_ANSWERS: usize = 20_000;

/// Bytes of source file tables kept between files before they are released.
const KEPT_TABLE_BYTES: usize = 32 << 20;

const KEPT_METHODS: [&str; 5] = [
    "getNonNullableType",
    "typeToString",
    "getTypeFromTypeNode",
    "getAliasSymbolOfType",
    "getApparentType",
];

#[derive(Serialize, Default, Clone)]
pub struct SessionCounts {
    pub program_files: usize,
    pub open_ms: u128,
    pub node_tables: usize,
    pub places_not_found: usize,
    pub requests: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub waiting_on_compiler_ms: u128,
}

pub struct Session {
    pub server: Server,
    pub project: Project,
    /// The compiler version, one of `compiler::SUPPORTED`.
    pub version: String,
    /// Folder of the tsconfig.
    pub directory: String,
    /// `rootDir` of the project, or the folder of the tsconfig.
    pub root: String,
    /// Every file of the program, as the compiler names it.
    pub files: Vec<String>,
    tables: FxHashMap<String, Arc<NodeTable>>,
    /// About how many bytes the tables of files that are no declaration files hold.
    source_bytes: usize,
    type_symbols: FxHashMap<u64, Option<Rc<Symbol>>>,
    properties: FxHashMap<(u64, String), Option<Rc<Symbol>>>,
    located: Kept<Rc<Symbol>>,
    typed: Kept<Type>,
    made: Made,
    aliased: FxHashMap<u64, Option<Rc<Symbol>>>,
    exports: FxHashMap<u64, Rc<Vec<Rc<Symbol>>>>,
    /// By the place of the method in `KEPT_METHODS`, the form of the answer and the question.
    answers: FxHashMap<(usize, TypeId, String), Box<dyn Any>>,
    signatures: signatures::Signatures,
    pub counts: SessionCounts,
    baseline: Baseline,
}

/// The server's totals when the session started: a server that served earlier projects counts them too.
#[derive(Clone, Copy)]
struct Baseline {
    requests: u64,
    sent: u64,
    received: u64,
    waited: std::time::Duration,
}

impl Baseline {
    fn of(server: &Server) -> Baseline {
        let channel = &server.channel;
        Baseline {
            requests: channel.requests,
            sent: channel.sent,
            received: channel.received,
            waited: channel.waited,
        }
    }
}

fn tsconfig_folder(tsconfig: &str) -> Result<String, String> {
    let absolute = std::path::absolute(tsconfig).map_err(|error| format!("{tsconfig}: {error}"))?;
    let path = absolute
        .to_str()
        .ok_or("the tsconfig path is not UTF-8")?
        .replace('\\', "/");
    Path::new(&path)
        .parent()
        .and_then(Path::to_str)
        .map(String::from)
        .ok_or_else(|| "the tsconfig has no folder".to_string())
}

/// What the config has at the place of a problem, which is a word on one line.
fn written_at(problem: &serde_json::Value) -> String {
    let at = |place: &str| usize::try_from(problem[place]["character"].as_u64()?).ok();
    let line = problem["sourceLines"][0]["text"].as_str().unwrap_or_default();
    let units: Vec<u16> = line.encode_utf16().collect();
    let written = at("startPosition").zip(at("endPosition"));
    let units = written.and_then(|(start, end)| units.get(start..end));
    String::from_utf16_lossy(units.unwrap_or_default())
}

/// Opens the project and checks its options: the project, the tsconfig's folder and the program's files.
fn load(server: &mut Server, tsconfig: &str) -> Result<(Project, String, Vec<String>), String> {
    let absolute = std::path::absolute(tsconfig).map_err(|error| format!("{tsconfig}: {error}"))?;
    let tsconfig = absolute
        .to_str()
        .ok_or("the tsconfig path is not UTF-8")?
        .replace('\\', "/");
    let directory = tsconfig_folder(&tsconfig)?;
    if !Path::new(&tsconfig).is_file() {
        return Err(format!("{tsconfig} does not exist"));
    }
    let project = server.open(&tsconfig)?;
    let problems = server.raw(&project, "getConfigFileParsingDiagnostics", serde_json::json!({}))?;
    let is_real = |problem: &&serde_json::Value| {
        let text = problem["text"].as_str().unwrap_or_default();
        !is_forgotten(problem["code"].as_i64().unwrap_or_default(), text, &written_at(problem))
    };
    if let Some(first) = problems.as_array().and_then(|problems| problems.iter().find(is_real)) {
        return Err(format!(
            "{tsconfig} has configuration errors: {}",
            first["text"].as_str().unwrap_or("unknown")
        ));
    }
    // A compiler option this compiler no longer has (a `baseUrl`, an old module resolution) is reported here
    // and otherwise ignored, so the program would differ from the one the option's author gets.
    let rejected = server.raw(&project, "getProgramDiagnostics", serde_json::json!({}))?;
    let is_option_error = |problem: &&serde_json::Value| {
        problem["code"]
            .as_u64()
            .is_some_and(|code| (5000..6000).contains(&code))
    };
    if let Some(first) = rejected
        .as_array()
        .and_then(|problems| problems.iter().find(is_option_error))
    {
        return Err(format!(
            "{tsconfig} uses compiler options this compiler rejects: {}",
            first["text"].as_str().unwrap_or("unknown")
        ));
    }
    let files = server.source_file_names(&project)?;
    Ok((project, directory, files))
}

impl Session {
    /// Starts the server and loads the project. Any error here means "no types from this compiler": the
    /// caller reports it and the check runs elsewhere.
    pub fn open(executable: &Path, tsconfig: &str) -> Result<Session, String> {
        let supported = compiler::supported(executable)?;
        let server = Server::start(executable, &supported, Path::new(&tsconfig_folder(tsconfig)?))?;
        Session::open_on(server, supported.version, tsconfig).map_err(|(error, _)| error)
    }

    /// Loads the project on a server that is already running, which keeps the files earlier projects parsed.
    /// On an error the server comes back, still usable when `Channel::is_usable` says so.
    pub fn open_on(mut server: Server, version: String, tsconfig: &str) -> Result<Session, (String, Server)> {
        let started = Instant::now();
        let baseline = Baseline::of(&server);
        match load(&mut server, tsconfig) {
            Ok((project, directory, files)) => {
                let root = project
                    .root_dir
                    .clone()
                    .filter(|root| Path::new(root).parent().is_some())
                    .unwrap_or_else(|| directory.clone())
                    .trim_end_matches('/')
                    .to_string();
                let counts = SessionCounts {
                    program_files: files.len(),
                    open_ms: started.elapsed().as_millis(),
                    ..SessionCounts::default()
                };
                Ok(Session {
                    version,
                    directory,
                    root,
                    files,
                    counts,
                    baseline,
                    ..Session::on(server, project)
                })
            }
            Err(error) => Err((error, server)),
        }
    }

    /// A session without a compiler or a project, for rules that run where no types are known.
    pub fn absent() -> Session {
        Session::on(
            Server::absent(),
            Project {
                id: 0,
                root_dir: None,
                options: serde_json::Value::Null,
                root_files: None,
            },
        )
    }

    fn on(server: Server, project: Project) -> Session {
        let baseline = Baseline::of(&server);
        Session {
            server,
            project,
            version: String::new(),
            directory: String::new(),
            root: String::new(),
            files: Vec::new(),
            tables: FxHashMap::default(),
            source_bytes: 0,
            type_symbols: FxHashMap::default(),
            properties: FxHashMap::default(),
            located: Kept::default(),
            typed: Kept::default(),
            made: Made::default(),
            aliased: FxHashMap::default(),
            exports: FxHashMap::default(),
            answers: FxHashMap::default(),
            signatures: Default::default(),
            counts: SessionCounts::default(),
            baseline,
        }
    }

    /// The server, for the next project.
    pub fn into_server(self) -> Server {
        self.server
    }

    /// A path of the program relative to the source root, when it is inside it.
    pub fn relative<'p>(&self, path: &'p str) -> Option<&'p str> {
        path.strip_prefix(self.root.as_str())?.strip_prefix('/')
    }

    /// The compiler's node table of a file, fetched once.
    pub fn table(&mut self, path: &str) -> Result<Arc<NodeTable>, String> {
        if let Some(table) = self.tables.get(path) {
            return Ok(Arc::clone(table));
        }
        let table = self.server.node_table(&self.project, path)?;
        self.tables.insert(path.to_string(), Arc::clone(&table));
        if !is_declaration_file(path) {
            self.source_bytes += table.full_size();
        }
        self.counts.node_tables += 1;
        Ok(table)
    }

    /// Whether the node table of a file is kept.
    pub fn has_table(&self, path: &str) -> bool {
        self.tables.contains_key(path)
    }

    /// Forgets the node table of a file, for checks that visit each file once.
    pub fn release_table(&mut self, path: &str) {
        if let Some(table) = self.tables.remove(path)
            && !is_declaration_file(path)
        {
            self.source_bytes -= table.full_size().min(self.source_bytes);
        }
    }

    /// Forgets the node tables of every file but the one being visited, keeping declaration files (the
    /// libraries every file's callees and forwarding questions reach again). Tables of the files that
    /// callees live in are otherwise held until the run ends; while they are small together they stay, because
    /// neighbouring files mostly reach the same callees. The kept answers are forgotten when there are many.
    pub fn release_tables_but_libraries(&mut self, current: &str) {
        self.typed.release_over(KEPT_ANSWERS);
        self.signatures.release();
        if self.answers.len() > KEPT_ANSWERS {
            self.answers.clear();
        }
        if self.source_bytes > KEPT_TABLE_BYTES {
            retain_libraries(&mut self.tables, current);
            self.source_bytes = 0;
        }
    }

    /// The compiler's node for one of the engine's tree: its kind there (or `None` for "the expression
    /// with this extent") and its extent in UTF-16 units.
    pub fn node(&mut self, path: &str, kind: Option<u32>, start: u32, end: u32) -> Result<Option<u32>, String> {
        let table = self.table(path)?;
        let found = match kind {
            Some(kind) => table.find(kind, start, end),
            None => table.find_outer(start, end),
        };
        if found.is_none() {
            if crate::engine::settings::debugging("trace") {
                eprintln!("no compiler node for {path} {kind:?} {start}-{end}");
            }
            self.counts.places_not_found += 1;
        }
        Ok(found)
    }

    /// The compiler's name for the node that `node` finds.
    pub fn handle(&mut self, path: &str, kind: Option<u32>, start: u32, end: u32) -> Result<Option<String>, String> {
        let Some(node) = self.node(path, kind, start, end)? else {
            return Ok(None);
        };
        Ok(Some(self.table(path)?.handle(node, path)))
    }

    pub fn symbols_at(&mut self, handles: &[String]) -> Result<Vec<Option<Symbol>>, String> {
        self.server.symbols_at(&self.project, handles)
    }

    pub fn types_at(&mut self, handles: &[String]) -> Result<Vec<Option<Type>>, String> {
        self.server.types_at(&self.project, handles)
    }

    /// `getTypeAtLocation` of one node by its handle.
    pub fn type_at(&mut self, handle: &str) -> Result<Option<Type>, String> {
        match parse_handle(handle) {
            Some((node, _, path)) => self.type_of(path, node),
            None => Err(format!("{handle} names no node")),
        }
    }

    /// `getTypeAtLocation` of one node by its number, kept while there are few.
    pub fn type_of(&mut self, path: &str, node: u32) -> Result<Option<Type>, String> {
        if let Some(known) = self.typed.known(path, node) {
            return Ok(known);
        }
        let found = self.types_of(path, &[node])?.pop().flatten();
        self.typed.keep(path, node, found.clone());
        Ok(found)
    }

    /// `getTypeAtLocation` of nodes of one file by their numbers, not kept.
    pub fn types_of(&mut self, path: &str, nodes: &[u32]) -> Result<Vec<Option<Type>>, String> {
        if let Some(found) = self.server.types_of_nodes(path, nodes) {
            return found;
        }
        let table = self.table(path)?;
        let handles: Vec<String> = nodes.iter().map(|node| table.handle(*node, path)).collect();
        self.types_at(&handles)
    }

    /// Asks for the types of a file's likely nodes in one question, so `type_of` finds them kept. When the
    /// server refuses the question, each node is asked on its own as before.
    pub fn types_ahead(&mut self, path: &str) -> Result<(), String> {
        let table = self.table(path)?;
        let nodes: Vec<u32> = likely_nodes(&table)
            .into_iter()
            .filter(|node| self.typed.known(path, *node).is_none())
            .collect();
        if let Ok(found) = self.types_of(path, &nodes) {
            for (node, kind) in nodes.iter().zip(found) {
                self.typed.keep(path, *node, kind);
            }
        }
        Ok(())
    }

    pub fn symbol_of_type(&mut self, kind: &Type) -> Result<Option<Rc<Symbol>>, String> {
        if let Some(known) = self.type_symbols.get(&kind.id) {
            return Ok(known.clone());
        }
        let symbol = self.server.symbol_of_type(&self.project, kind, &mut self.made)?;
        self.type_symbols.insert(kind.id, symbol.clone());
        Ok(symbol)
    }

    pub fn property_of(&mut self, kind: u64, name: &str) -> Result<Option<Rc<Symbol>>, String> {
        let key = (kind, name.to_string());
        if let Some(known) = self.properties.get(&key) {
            return Ok(known.clone());
        }
        let property = self.server.property_of(&self.project, kind, name, &mut self.made)?;
        self.properties.insert(key, property.clone());
        Ok(property)
    }

    /// Fills the kept answers of `property_of` for one name on several types, asked in one group.
    pub fn properties_ahead(&mut self, kinds: &[u64], name: &str) -> Result<(), String> {
        let missing: Vec<u64> = kinds
            .iter()
            .copied()
            .filter(|kind| !self.properties.contains_key(&(*kind, name.to_string())))
            .collect();
        let questions = missing
            .iter()
            .map(|kind| serde_json::json!({ "type": kind, "name": name }))
            .collect();
        let found: Vec<Option<Symbol>> = self.ask_many("getPropertyOfType", questions)?;
        for (kind, property) in missing.into_iter().zip(found) {
            self.properties.insert((kind, name.to_string()), property.map(Rc::new));
        }
        Ok(())
    }

    /// Any question of the server, decoded. Questions whose answer depends only on the snapshot are asked
    /// once per run.
    pub fn ask<T: Answer>(&mut self, method: &str, parameters: serde_json::Value) -> Result<T, String> {
        let Some(place) = KEPT_METHODS.iter().position(|kept| *kept == method) else {
            return self.server.answer(&self.project, method, parameters);
        };
        let key = (place, TypeId::of::<T>(), parameters.to_string());
        if let Some(known) = self.answers.get(&key).and_then(|known| known.downcast_ref::<T>()) {
            return Ok(known.clone());
        }
        let answer: T = self.server.answer(&self.project, method, parameters)?;
        self.answers.insert(key, Box::new(answer.clone()));
        Ok(answer)
    }

    /// `getSymbolAtLocation` of one node by its handle, asked once.
    pub fn symbol_at(&mut self, handle: &str) -> Result<Option<Rc<Symbol>>, String> {
        let (node, _, path) = parse_handle(handle).ok_or_else(|| format!("{handle} names no node"))?;
        if let Some(known) = self.located.known(path, node) {
            return Ok(known);
        }
        if let Some(located) = self.locate(path, &[node]) {
            located?;
            return Ok(self.located.known(path, node).flatten());
        }
        let symbol: Option<Symbol> = self.ask("getSymbolAtLocation", serde_json::json!({ "location": handle }))?;
        let symbol = symbol.map(Rc::new);
        self.located.keep(path, node, symbol.clone());
        Ok(symbol)
    }

    /// The same by the number of the node.
    pub fn symbol_of(&mut self, path: &str, node: u32) -> Result<Option<Rc<Symbol>>, String> {
        if let Some(known) = self.located.known(path, node) {
            return Ok(known);
        }
        if let Some(located) = self.locate(path, &[node]) {
            located?;
            return Ok(self.located.known(path, node).flatten());
        }
        let handle = self.table(path)?.handle(node, path);
        self.symbol_at(&handle)
    }

    /// Asks the linked compiler for the symbols of nodes of one file; `None` when another compiler answers.
    fn locate(&mut self, path: &str, nodes: &[u32]) -> Option<Result<(), String>> {
        let found = self.server.symbols_of_nodes(path, nodes, &mut self.made)?;
        Some(found.map(|found| {
            for (node, symbol) in nodes.iter().zip(found) {
                self.located.keep(path, *node, symbol);
            }
        }))
    }

    /// Fills the kept answers of `symbol_at` for many nodes, with one question for each file.
    pub fn symbols_ahead(&mut self, handles: &[String]) -> Result<(), String> {
        let mut missing: Vec<(&str, u32, &String)> = Vec::new();
        for handle in handles {
            let (node, _, path) = parse_handle(handle).ok_or_else(|| format!("{handle} names no node"))?;
            if self.located.known(path, node).is_none() {
                missing.push((path, node, handle));
            }
        }
        for asked in missing.chunk_by(|left, right| left.0 == right.0) {
            let nodes: Vec<u32> = asked.iter().map(|(_, node, _)| *node).collect();
            if let Some(located) = self.locate(asked[0].0, &nodes) {
                located?;
                continue;
            }
            let named: Vec<String> = asked.iter().map(|(_, _, handle)| (*handle).clone()).collect();
            for ((path, node, _), symbol) in asked.iter().zip(self.symbols_at(&named)?) {
                self.located.keep(path, *node, symbol.map(Rc::new));
            }
        }
        Ok(())
    }

    /// The same for nodes of one file by their numbers.
    pub fn symbols_of_ahead(&mut self, path: &str, nodes: &[u32]) -> Result<(), String> {
        let missing: Vec<u32> = nodes
            .iter()
            .copied()
            .filter(|node| self.located.known(path, *node).is_none())
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        if let Some(located) = self.locate(path, &missing) {
            return located;
        }
        let table = self.table(path)?;
        let handles: Vec<String> = missing.iter().map(|node| table.handle(*node, path)).collect();
        self.symbols_ahead(&handles)
    }

    /// Many questions of one method, asked without waiting for each answer.
    pub fn ask_many<T: Answer>(&mut self, method: &str, parameters: Vec<serde_json::Value>) -> Result<Vec<T>, String> {
        if parameters.is_empty() {
            return Ok(Vec::new());
        }
        self.server.answer_many(&self.project, method, parameters)
    }

    /// Fills the kept answers of `aliased` for the aliases among these symbols.
    pub fn aliased_ahead<'s>(&mut self, symbols: impl IntoIterator<Item = &'s Symbol>) -> Result<(), String> {
        let mut missing: Vec<u64> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for symbol in symbols {
            if symbol.flags & super::tables::symbol_flags::ALIAS != 0
                && !self.aliased.contains_key(&symbol.id)
                && seen.insert(symbol.id)
            {
                missing.push(symbol.id);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let found = match self.server.aliased_symbols(&missing, &mut self.made) {
            Some(found) => found?,
            None => {
                let questions = missing.iter().map(|id| serde_json::json!({ "symbol": id })).collect();
                let found: Vec<Option<Symbol>> = self.ask_many("getAliasedSymbol", questions)?;
                found.into_iter().map(|target| target.map(Rc::new)).collect()
            }
        };
        self.aliased.extend(missing.into_iter().zip(found));
        Ok(())
    }

    /// The kept answer of `symbol_at`, when it was asked.
    pub fn known_symbol_at(&self, handle: &str) -> Option<Option<Rc<Symbol>>> {
        let (node, _, path) = parse_handle(handle)?;
        self.known_symbol_of(path, node)
    }

    /// The same by the number of the node.
    pub fn known_symbol_of(&self, path: &str, node: u32) -> Option<Option<Rc<Symbol>>> {
        self.located.known(path, node)
    }

    /// What an alias stands for; `None` when it resolves to nothing.
    pub fn aliased(&mut self, symbol: &Symbol) -> Result<Option<Rc<Symbol>>, String> {
        if let Some(known) = self.aliased.get(&symbol.id) {
            return Ok(known.clone());
        }
        let target = match self.server.aliased_symbols(&[symbol.id], &mut self.made) {
            Some(found) => found?.pop().flatten(),
            None => {
                let question = serde_json::json!({ "symbol": symbol.id });
                self.ask::<Option<Symbol>>("getAliasedSymbol", question)?.map(Rc::new)
            }
        };
        self.aliased.insert(symbol.id, target.clone());
        Ok(target)
    }

    /// The symbol itself, or what it stands for when it is an alias.
    pub fn resolved(&mut self, symbol: Option<Rc<Symbol>>) -> Result<Option<Rc<Symbol>>, String> {
        match symbol {
            Some(symbol) if symbol.flags & super::tables::symbol_flags::ALIAS != 0 => self.aliased(&symbol),
            other => Ok(other),
        }
    }

    pub fn exports_of(&mut self, module: &Symbol) -> Result<Rc<Vec<Rc<Symbol>>>, String> {
        if let Some(known) = self.exports.get(&module.id) {
            return Ok(Rc::clone(known));
        }
        let exports: Option<Vec<Symbol>> =
            self.ask("getExportsOfModule", serde_json::json!({ "symbol": module.id }))?;
        let exports = Rc::new(exports.unwrap_or_default().into_iter().map(Rc::new).collect::<Vec<_>>());
        self.exports.insert(module.id, Rc::clone(&exports));
        Ok(exports)
    }

    pub fn counts(&self) -> SessionCounts {
        let mut counts = self.counts.clone();
        let channel = &self.server.channel;
        counts.requests = channel.requests - self.baseline.requests;
        counts.bytes_sent = channel.sent - self.baseline.sent;
        counts.bytes_received = channel.received - self.baseline.received;
        counts.waiting_on_compiler_ms = channel.waited.saturating_sub(self.baseline.waited).as_millis();
        counts
    }
}

fn retain_libraries<V>(tables: &mut FxHashMap<String, V>, current: &str) {
    tables.retain(|path, _| path == current || is_declaration_file(path));
}

#[cfg(test)]
mod tables_tests {
    use super::retain_libraries;
    use rustc_hash::FxHashMap;

    #[test]
    fn keeps_the_visited_file_and_declaration_files_only() {
        let mut tables: FxHashMap<String, u8> = ["/p/a.ts", "/p/b.ts", "/p/lib.d.ts", "/p/c.d.mts"]
            .iter()
            .map(|path| (path.to_string(), 0))
            .collect();
        retain_libraries(&mut tables, "/p/a.ts");
        let mut kept: Vec<&str> = tables.keys().map(String::as_str).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["/p/a.ts", "/p/c.d.mts", "/p/lib.d.ts"]);
    }
}
