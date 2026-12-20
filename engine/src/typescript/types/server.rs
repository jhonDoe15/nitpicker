//! The questions the engine asks the API server, one method each. Answers are plain data: ids of types
//! and symbols stay valid for the life of the snapshot.
use super::channel::Channel;
use super::nodes::NodeTable;
use super::protocol::References;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Deserialize, Clone, Debug)]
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
    if let Some(private) = name.strip_prefix("__#").and_then(|rest| rest.split_once('@')).map(|(_, private)| private).filter(|private| private.starts_with('#')) {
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
    /// The tsconfig of the project loaded last, closed when the next one is loaded.
    opened: Option<String>,
    /// Files the server has read, with what they looked like then: a file changed since is read again.
    read: Arc<Mutex<HashMap<String, Option<Stamp>>>>,
    /// When the last project began to load: a file written after that may have been read before the write.
    loading_since: std::time::SystemTime,
    /// The symbols the server sent for the project loaded last, for the questions that name them. A server that
    /// answers the calls of a whole run would hold every symbol of every project it loaded if they were kept.
    pub(crate) references: References,
    /// The project of the questions, for symbols that belong to the snapshot rather than a file.
    project: u64,
    /// How many of a shared compiler's file changes the snapshot holds.
    seen: usize,
}

impl Server {
    pub fn start(executable: &Path, directory: &Path) -> Result<Server, String> {
        Server::started(Channel::start(executable, directory), executable)
    }

    /// A server whose compiler answers several calls at once: each call asks on a server of its own from `another`.
    pub fn start_shared(executable: &Path, directory: &Path) -> Result<Server, String> {
        Server::started(Channel::start_shared(executable, directory), executable)
    }

    fn started(channel: std::io::Result<Channel>, executable: &Path) -> Result<Server, String> {
        let mut channel = channel.map_err(|error| format!("cannot start {}: {error}", executable.display()))?;
        channel.request("initialize", b"null")?;
        Ok(Server::on(channel, Arc::default()))
    }

    fn on(channel: Channel, read: Arc<Mutex<HashMap<String, Option<Stamp>>>>) -> Server {
        Server {
            channel,
            snapshot: 0,
            opened: None,
            read,
            loading_since: std::time::SystemTime::now(),
            references: References::default(),
            project: 0,
            seen: 0,
        }
    }

    /// A server for one more call on the same shared compiler, starting from the latest snapshot that calls on it
    /// made, so it parses again only what its own program adds. None for a compiler of this server's own.
    pub fn another(&self) -> Option<Server> {
        let mut server = Server::on(self.channel.another()?, Arc::clone(&self.read));
        if let Some((snapshot, project, seen)) = server.channel.shared().and_then(|shared| shared.snapshots.join()) {
            server.snapshot = snapshot;
            server.opened = project;
            server.seen = seen;
        }
        Some(server)
    }

    /// Stops using this call's snapshot on a shared compiler, releasing what no call uses any more.
    pub fn leave(&mut self) {
        let snapshot = std::mem::take(&mut self.snapshot);
        self.opened = None;
        let released = match self.channel.shared() {
            Some(shared) if snapshot != 0 => shared.snapshots.leave(snapshot),
            _ => return,
        };
        self.release(&released);
    }

    fn release(&mut self, snapshots: &[u64]) {
        for snapshot in snapshots {
            if self.channel.request("release", json!({ "snapshot": snapshot }).to_string().as_bytes()).is_err() {
                return;
            }
        }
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

    fn read<T: for<'de> Deserialize<'de>>(&mut self, method: &str, parameters: Value) -> Result<T, String> {
        serde_json::from_value(self.ask(method, parameters)?).map_err(|error| format!("{method}: {error}"))
    }

    /// A new snapshot of the server's projects, made from the one before, which is released: the server keeps
    /// a snapshot's programs and types until then. An update that changes nothing answers with the same
    /// snapshot, held once more.
    fn update(&mut self, changes: Value) -> Result<Value, String> {
        let answer = if self.snapshot == 0 {
            self.ask("createSnapshot", changes)?
        } else {
            self.ask("updateSnapshot", json!({ "snapshot": self.snapshot, "changes": changes }))?
        };
        let snapshot = answer["snapshot"].as_u64().ok_or("no snapshot")?;
        let from = std::mem::replace(&mut self.snapshot, snapshot);
        let opened = answer["projects"].as_array().filter(|projects| projects.len() == 1).and_then(|projects| projects[0]["configFileName"].as_str());
        if let Some(shared) = self.channel.shared() {
            let released = shared.snapshots.adopt(snapshot, (opened.map(String::from), self.seen), from);
            self.release(&released);
        } else if from != 0 {
            self.ask("release", json!({ "snapshot": from }))?;
        }
        Ok(answer)
    }

    /// Loads the project of one tsconfig. The program is built here; types are computed when first asked.
    /// The project loaded before is closed in the same step, so the files both programs hold are parsed once.
    pub fn open(&mut self, tsconfig: &str) -> Result<Project, String> {
        let opened = self.load(tsconfig);
        if opened.is_err() {
            self.channel.mark_broken();
        }
        opened
    }

    fn load(&mut self, tsconfig: &str) -> Result<Project, String> {
        self.loading_since = std::time::SystemTime::now();
        self.references.forget();
        if self.opened.as_deref() == Some(tsconfig) {
            self.update(json!({ "closeProjects": [tsconfig] }))?;
            self.opened = None;
        }
        let closed: Vec<String> = self.opened.take().into_iter().collect();
        let (changed, deleted) = self.changed_files();
        let changes = json!({ "changed": changed, "deleted": deleted });
        let answer = self.update(json!({ "openProjects": [tsconfig], "closeProjects": closed, "fileNotifications": changes }))?;
        self.opened = Some(tsconfig.to_string());
        let project = answer["projects"]
            .as_array()
            .and_then(|projects| projects.iter().find(|project| project["configFileName"] == tsconfig))
            .ok_or_else(|| format!("{tsconfig} is not among the opened projects"))?;
        let options = &project["parsedCommandLine"]["options"];
        let id = project["handle"].as_u64().ok_or_else(|| format!("{tsconfig} came back without a project number"))?;
        self.project = id;
        let root_files = project["parsedCommandLine"]["fileNames"].as_array().map(Vec::len);
        Ok(Project { id, root_dir: options["rootDir"].as_str().map(String::from), options: options.clone(), root_files })
    }

    /// Closes the project loaded last and releases its snapshot, so the server holds no program or types until
    /// the next project is loaded.
    pub fn close(&mut self) -> Result<(), String> {
        let Some(tsconfig) = self.opened.take() else {
            return Ok(());
        };
        self.references.forget();
        let closed = self.update(json!({ "closeProjects": [tsconfig] }));
        if closed.is_err() {
            self.channel.mark_broken();
        }
        closed.map(|_| ())
    }

    pub fn node_table(&mut self, project: &Project, file: &str) -> Result<NodeTable, String> {
        let parameters = json!({ "snapshot": self.snapshot, "project": project.id, "file": file });
        NodeTable::read(self.channel.request("getSourceFile", parameters.to_string().as_bytes())?).map_err(|error| format!("{file}: {error}"))
    }

    pub fn symbols_at(&mut self, project: &Project, locations: &[String]) -> Result<Vec<Option<Symbol>>, String> {
        if locations.is_empty() {
            return Ok(Vec::new());
        }
        self.read("getSymbolsAtLocations", json!({ "snapshot": self.snapshot, "project": project.id, "locations": locations }))
    }

    /// Symbols of the tokens that start at these offsets of one file: no node table needed.
    pub fn symbols_at_positions(&mut self, project: &Project, file: &str, positions: &[u32]) -> Result<Vec<Option<Symbol>>, String> {
        if positions.is_empty() {
            return Ok(Vec::new());
        }
        self.read("getSymbolsAtPositions", json!({ "snapshot": self.snapshot, "project": project.id, "file": file, "positions": positions }))
    }

    pub fn types_at(&mut self, project: &Project, locations: &[String]) -> Result<Vec<Option<Type>>, String> {
        if locations.is_empty() {
            return Ok(Vec::new());
        }
        self.read("getTypeAtLocations", json!({ "snapshot": self.snapshot, "project": project.id, "locations": locations }))
    }

    pub fn symbol_of_type(&mut self, project: &Project, kind: &Type) -> Result<Option<Symbol>, String> {
        if kind.symbol.is_none() {
            return Ok(None);
        }
        self.read("getSymbolOfType", json!({ "snapshot": self.snapshot, "project": project.id, "objectId": kind.id }))
    }

    pub fn properties_of(&mut self, project: &Project, kind: u64) -> Result<Vec<Symbol>, String> {
        let found: Option<Vec<Symbol>> = self.read("getPropertiesOfType", json!({ "snapshot": self.snapshot, "project": project.id, "type": kind }))?;
        Ok(found.unwrap_or_default())
    }

    pub fn property_of(&mut self, project: &Project, kind: u64, name: &str) -> Result<Option<Symbol>, String> {
        self.read("getPropertyOfType", json!({ "snapshot": self.snapshot, "project": project.id, "type": kind, "name": name }))
    }

    pub fn type_of_symbol_at(&mut self, project: &Project, symbol: u64, location: &str) -> Result<Option<Type>, String> {
        self.read("getTypeOfSymbolAtLocation", json!({ "snapshot": self.snapshot, "project": project.id, "symbol": symbol, "location": location }))
    }

    /// `construct` false asks for call signatures.
    pub fn signatures_of(&mut self, project: &Project, kind: u64, construct: bool) -> Result<Vec<Signature>, String> {
        let found: Option<Vec<Signature>> =
            self.read("getSignaturesOfType", json!({ "snapshot": self.snapshot, "project": project.id, "type": kind, "kind": u8::from(construct) }))?;
        Ok(found.unwrap_or_default())
    }

    pub fn type_text(&mut self, project: &Project, kind: u64) -> Result<String, String> {
        self.read("typeToString", json!({ "snapshot": self.snapshot, "project": project.id, "type": kind }))
    }

    /// Any other question, decoded: `parameters` without the snapshot and the project.
    pub fn answer<T: for<'de> Deserialize<'de>>(&mut self, project: &Project, method: &str, mut parameters: Value) -> Result<T, String> {
        parameters["snapshot"] = json!(self.snapshot);
        parameters["project"] = json!(project.id);
        self.read(method, parameters)
    }

    /// Many questions of one method in one exchange, answers in the order of the questions.
    pub fn answer_many<T: for<'de> Deserialize<'de>>(&mut self, project: &Project, method: &str, parameters: Vec<Value>) -> Result<Vec<T>, String> {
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
            .map(|body| self.decoded(method, body).and_then(|answer| serde_json::from_value(answer).map_err(|error| format!("{method}: {error}"))))
            .collect()
    }

    /// Any other method of the server, for questions that have no wrapper yet.
    pub fn raw(&mut self, project: &Project, method: &str, mut parameters: Value) -> Result<Value, String> {
        parameters["snapshot"] = json!(self.snapshot);
        parameters["project"] = json!(project.id);
        self.ask(method, parameters)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.leave();
    }
}

#[path = "server_files.rs"]
mod files;
#[path = "server_idle.rs"]
mod idle;
use files::Stamp;
