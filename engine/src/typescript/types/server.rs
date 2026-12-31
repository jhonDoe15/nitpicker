//! The questions the engine asks the API server, one method each. Answers are plain data: ids of types
//! and symbols stay valid for the life of the snapshot.
mod shared;
mod signatures;

use super::channel::Channel;
use super::compiler::Supported;
use super::direct::{self, Answer, Direct, Made};
use super::held::Held;
use super::nodes::NodeTable;
use super::protocol::References;
use crate::typescript::resolve::extends_in_a_circle;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use tsrs_checker::Checker;
use tsrs_compiler::Program;

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Symbol {
    pub id: u64,
    #[serde(deserialize_with = "plain_name")]
    pub name: String,
    #[serde(default)]
    pub flags: u32,
    #[serde(default)]
    pub declarations: Vec<String>,
    #[serde(default, rename = "valueDeclaration")]
    pub value_declaration: Option<String>,
}

/// The server sends names as the compiler stores them: a name that starts with two underscores has a third
/// one in front. Callers get the name as written in the source.
fn plain_name<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let name = String::deserialize(deserializer)?;
    Ok(unescaped(name))
}

pub fn unescaped(mut name: String) -> String {
    if let Some(private) = name
        .strip_prefix("__#")
        .and_then(|rest| rest.split_once('@'))
        .map(|(_, private)| private)
        .filter(|private| private.starts_with('#'))
    {
        return private.to_string();
    }
    if name.starts_with("___") {
        name.remove(0);
    }
    name
}

#[derive(Deserialize, Clone, Debug)]
pub struct Type {
    pub id: u64,
    pub flags: u32,
    #[serde(default, rename = "objectFlags")]
    pub object_flags: u32,
    #[serde(default)]
    pub symbol: Option<u64>,
    #[serde(default, rename = "aliasSymbol")]
    pub alias_symbol: Option<u64>,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default, rename = "intrinsicName")]
    pub intrinsic_name: Option<String>,
    #[serde(default)]
    pub target: Option<u64>,
    #[serde(default, rename = "isTupleType")]
    pub is_tuple: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Signature {
    pub id: u64,
    #[serde(default)]
    pub declaration: Option<String>,
}

/// What a call of a function with a type predicate says of an argument.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Predicate {
    pub kind: u32,
    /// The parameter it is about; below zero for `this`.
    #[serde(default, rename = "parameterIndex")]
    pub parameter_index: Option<i64>,
    /// Whether it names a type, as `asserts value` does not.
    #[serde(default, rename = "type", deserialize_with = "is_given")]
    pub has_type: bool,
}

fn is_given<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Option::<serde::de::IgnoredAny>::deserialize(deserializer).map(|given| given.is_some())
}

#[derive(Clone)]
pub struct Project {
    /// The server's number for the project, valid while it stays open.
    pub id: u64,
    pub root_dir: Option<String>,
    pub options: Value,
    /// How many files the tsconfig names, before imports are followed; none when the server did not list them.
    pub root_files: Option<usize>,
}

pub struct Server {
    pub channel: Channel,
    snapshot: u64,
    /// The symbols the server sent for the project loaded last, for the questions that name them. A server that
    /// answers the calls of a whole run would hold every symbol of every project it loaded if they were kept.
    pub(crate) references: References,
    /// The project of the questions, for symbols that belong to the snapshot rather than a file.
    project: u64,
    /// The open project of the linked compiler, from the first question about a node, a type or a symbol.
    direct: Option<Box<Direct>>,
    /// The snapshot, once other servers may ask about its project too.
    held: Option<Arc<Held>>,
    /// Whether another server loaded the project.
    is_joined: bool,
}

/// The linked compiler outlives this way to it while others ask it, and would keep the program loaded for them.
impl Drop for Server {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.channel.mark_broken();
        }
        if self.is_linked() {
            let released = self.close();
            drop(released);
        }
    }
}

impl Server {
    pub fn start(executable: &Path, supported: &Supported, directory: &Path) -> Result<Server, String> {
        if supported.is_linked {
            return Server::started(Channel::linked(executable, directory), executable);
        }
        Server::started(Channel::start(executable, directory), executable)
    }

    fn started(channel: std::io::Result<Channel>, executable: &Path) -> Result<Server, String> {
        let mut channel = channel.map_err(|error| format!("cannot start {}: {error}", executable.display()))?;
        channel.request("initialize", b"null")?;
        Ok(Server::over(channel))
    }

    /// No server at all: every question fails.
    pub fn absent() -> Server {
        Server::over(Channel::absent())
    }

    fn over(channel: Channel) -> Server {
        Server {
            channel,
            snapshot: 0,
            references: References::default(),
            project: 0,
            direct: None,
            held: None,
            is_joined: false,
        }
    }

    /// Whether the compiler is part of the engine. It has no round trips to save, so nothing is asked ahead of need.
    pub fn is_linked(&self) -> bool {
        self.channel.linked_compiler().is_some()
    }

    /// The linked compiler's open project; `None` when another compiler answers over a pipe.
    fn directly(&mut self) -> Result<Option<&mut Direct>, String> {
        if self.direct.is_none()
            && let Some(linked) = self.channel.linked_compiler()
        {
            let joined = self.held.clone().filter(|_| self.is_joined);
            self.direct = Some(Box::new(linked.direct((self.snapshot, self.project), joined)?));
        }
        Ok(self.direct.as_deref_mut())
    }

    fn ask(&mut self, method: &str, mut parameters: Value) -> Result<Value, String> {
        self.references.write(&mut parameters, self.snapshot, self.project)?;
        let body = self.channel.request(method, parameters.to_string().as_bytes())?;
        self.decoded(method, &body)
    }

    fn decoded(&mut self, method: &str, body: &[u8]) -> Result<Value, String> {
        if body.is_empty() {
            return Ok(Value::Null);
        }
        let mut answer = serde_json::from_slice(body).map_err(|error| format!("{method}: {error}"))?;
        self.references.read(&mut answer);
        Ok(answer)
    }

    fn read<T: Answer>(&mut self, method: &str, parameters: Value) -> Result<T, String> {
        if direct::answers(method)
            && let Some(found) = self.direct_answers(method, std::slice::from_ref(&parameters))
        {
            return found?.pop().ok_or_else(|| format!("{method}: no answer"));
        }
        serde_json::from_value(self.ask(method, parameters)?).map_err(|error| format!("{method}: {error}"))
    }

    /// The answers of the linked compiler; `None` when another compiler answers.
    fn direct_answers<T: Answer>(&mut self, method: &str, questions: &[Value]) -> Option<Result<Vec<T>, String>> {
        self.directly_answered(method, questions.len(), |direct| direct.answer(method, questions))
    }

    /// `Direct::lent`; `None` when another compiler than the linked one answers.
    pub fn lent<T>(&mut self, work: impl FnOnce(&'static Program, &mut Checker) -> T) -> Option<Result<T, String>> {
        match self.directly() {
            Ok(direct) => direct.map(|direct| direct.lent(work)),
            Err(error) => Some(Err(error)),
        }
    }

    /// A held snapshot goes with the last server that holds it.
    fn release(&mut self, snapshot: u64) -> Result<(), String> {
        self.is_joined = false;
        if self.held.take().is_none() && snapshot != 0 {
            self.ask("release", json!({ "snapshot": snapshot }))?;
        }
        Ok(())
    }

    /// Loads the project of one tsconfig. The program is built here; types are computed when first asked. Each project
    /// gets a new snapshot, so the compiler reads the file system again: one made from the last would keep its folder
    /// listings and file lists. The last one is released only then, so the files both programs hold stay parsed.
    /// A project whose configs extend each other in a circle loads in a session of its own: tsrs 7.1.0-rc.3 locked a config
    /// while it read the one above, so two such loads in one session could wait for each other forever.
    pub fn open(&mut self, tsconfig: &str) -> Result<Project, String> {
        let opened = self.load(tsconfig);
        if opened.is_err() {
            self.channel.mark_broken();
        }
        opened
    }

    fn load(&mut self, tsconfig: &str) -> Result<Project, String> {
        self.references.forget();
        self.direct = None;
        if self.is_linked() && extends_in_a_circle(tsconfig) {
            self.close()?;
            self.channel.leave_others();
        }
        let answer = self.ask("createSnapshot", json!({ "openProjects": [tsconfig] }))?;
        let made = answer["snapshot"].as_u64().ok_or("no snapshot")?;
        let before = std::mem::replace(&mut self.snapshot, made);
        self.release(before)?;
        let project = answer["projects"]
            .as_array()
            .and_then(|projects| projects.iter().find(|project| project["configFileName"] == tsconfig))
            .ok_or_else(|| format!("{tsconfig} is not among the opened projects"))?;
        let options = &project["parsedCommandLine"]["options"];
        let id = project["handle"]
            .as_u64()
            .ok_or_else(|| format!("{tsconfig} came back without a project number"))?;
        self.project = id;
        let root_files = project["parsedCommandLine"]["fileNames"].as_array().map(Vec::len);
        Ok(Project {
            id,
            root_dir: options["rootDir"].as_str().map(String::from),
            options: options.clone(),
            root_files,
        })
    }

    /// Releases the snapshot, so the server holds no program or types until the next project is loaded.
    pub fn close(&mut self) -> Result<(), String> {
        self.references.forget();
        self.direct = None;
        let snapshot = std::mem::take(&mut self.snapshot);
        let released = self.release(snapshot);
        if released.is_err() {
            self.channel.mark_broken();
        }
        released
    }

    /// The files of the program.
    pub fn source_file_names(&mut self, project: &Project) -> Result<Vec<String>, String> {
        self.read(
            "getSourceFileNames",
            json!({ "snapshot": self.snapshot, "project": project.id }),
        )
    }

    /// The files a tsconfig names, before imports are followed. No program is loaded for it.
    pub fn root_files_of(&mut self, tsconfig: &str) -> Result<Vec<String>, String> {
        let mut parsed = self.ask("parseConfigFile", json!({ "file": tsconfig }))?;
        serde_json::from_value(parsed["fileNames"].take()).map_err(|error| format!("{tsconfig}: {error}"))
    }

    pub fn node_table(&mut self, project: &Project, file: &str) -> Result<Arc<NodeTable>, String> {
        let started = Instant::now();
        if let Some(direct) = self.directly()? {
            let table = direct.table(file).map_err(|error| format!("{file}: {error}"));
            self.channel.answered_directly("getSourceFile", 1, started);
            return table;
        }
        let parameters = json!({ "snapshot": self.snapshot, "project": project.id, "file": file });
        NodeTable::read(
            self.channel
                .request("getSourceFile", parameters.to_string().as_bytes())?,
        )
        .map(Arc::new)
        .map_err(|error| format!("{file}: {error}"))
    }

    pub fn symbols_at(&mut self, project: &Project, locations: &[String]) -> Result<Vec<Option<Symbol>>, String> {
        if locations.is_empty() {
            return Ok(Vec::new());
        }
        self.read(
            "getSymbolsAtLocations",
            json!({ "snapshot": self.snapshot, "project": project.id, "locations": locations }),
        )
    }

    /// Symbols of the tokens that start at these offsets of one file: no node table needed.
    #[cfg(test)]
    pub fn symbols_at_positions(
        &mut self,
        project: &Project,
        file: &str,
        positions: &[u32],
    ) -> Result<Vec<Option<Symbol>>, String> {
        if positions.is_empty() {
            return Ok(Vec::new());
        }
        self.read(
            "getSymbolsAtPositions",
            json!({ "snapshot": self.snapshot, "project": project.id, "file": file, "positions": positions }),
        )
    }

    pub fn types_at(&mut self, project: &Project, locations: &[String]) -> Result<Vec<Option<Type>>, String> {
        if locations.is_empty() {
            return Ok(Vec::new());
        }
        self.read(
            "getTypeAtLocations",
            json!({ "snapshot": self.snapshot, "project": project.id, "locations": locations }),
        )
    }

    /// The types of nodes of one file by their numbers; `None` when another compiler answers, which knows nodes by
    /// their handles.
    pub fn types_of_nodes(&mut self, path: &str, nodes: &[u32]) -> Option<Result<Vec<Option<Type>>, String>> {
        self.directly_answered("getTypeAtLocations", nodes.len(), |direct| {
            direct.types_of_nodes(path, nodes)
        })
    }

    /// The symbols of nodes of one file by their numbers; `None` when another compiler answers.
    pub fn symbols_of_nodes(
        &mut self,
        path: &str,
        nodes: &[u32],
        made: &mut Made,
    ) -> Option<Result<Vec<Option<Rc<Symbol>>>, String>> {
        self.directly_answered("getSymbolsAtLocations", 1, |direct| {
            direct.symbols_of_nodes(path, nodes, made)
        })
    }

    /// What aliases stand for, by their numbers; `None` when another compiler answers.
    pub fn aliased_symbols(
        &mut self,
        symbols: &[u64],
        made: &mut Made,
    ) -> Option<Result<Vec<Option<Rc<Symbol>>>, String>> {
        self.directly_answered("getAliasedSymbol", symbols.len(), |direct| {
            direct.aliased_symbols(symbols, made)
        })
    }

    fn directly_answered<T>(
        &mut self,
        method: &str,
        questions: usize,
        ask: impl FnOnce(&mut Direct) -> Result<T, String>,
    ) -> Option<Result<T, String>> {
        let started = Instant::now();
        let found = match self.directly() {
            Ok(direct) => ask(direct?),
            Err(error) => Err(error),
        };
        self.channel.answered_directly(method, questions, started);
        Some(found.map_err(|error| format!("{method}: {error}")))
    }

    pub fn properties_of(&mut self, project: &Project, kind: u64) -> Result<Vec<Symbol>, String> {
        let found: Option<Vec<Symbol>> = self.read(
            "getPropertiesOfType",
            json!({ "snapshot": self.snapshot, "project": project.id, "type": kind }),
        )?;
        Ok(found.unwrap_or_default())
    }

    pub fn type_of_symbol_at(
        &mut self,
        project: &Project,
        symbol: u64,
        location: &str,
    ) -> Result<Option<Type>, String> {
        self.read(
            "getTypeOfSymbolAtLocation",
            json!({ "snapshot": self.snapshot, "project": project.id, "symbol": symbol, "location": location }),
        )
    }

    /// Any other question, decoded: `parameters` without the snapshot and the project.
    pub fn answer<T: Answer>(&mut self, project: &Project, method: &str, mut parameters: Value) -> Result<T, String> {
        parameters["snapshot"] = json!(self.snapshot);
        parameters["project"] = json!(project.id);
        self.read(method, parameters)
    }

    /// Many questions of one method in one exchange, answers in the order of the questions.
    pub fn answer_many<T: Answer>(
        &mut self,
        project: &Project,
        method: &str,
        parameters: Vec<Value>,
    ) -> Result<Vec<T>, String> {
        if direct::answers(method)
            && let Some(found) = self.direct_answers(method, &parameters)
        {
            return found;
        }
        let mut payloads = Vec::with_capacity(parameters.len());
        for mut parameters in parameters {
            parameters["snapshot"] = json!(self.snapshot);
            parameters["project"] = json!(project.id);
            self.references.write(&mut parameters, self.snapshot, project.id)?;
            payloads.push(parameters.to_string().into_bytes());
        }
        let bodies = self.channel.request_many(method, &payloads)?;
        bodies
            .iter()
            .map(|body| {
                self.decoded(method, body)
                    .and_then(|answer| serde_json::from_value(answer).map_err(|error| format!("{method}: {error}")))
            })
            .collect()
    }

    /// Any other method of the server, for questions that have no wrapper yet.
    pub fn raw(&mut self, project: &Project, method: &str, mut parameters: Value) -> Result<Value, String> {
        parameters["snapshot"] = json!(self.snapshot);
        parameters["project"] = json!(project.id);
        self.read(method, parameters)
    }
}
