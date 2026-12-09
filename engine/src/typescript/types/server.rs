//! The questions the engine asks the API server, one method each. Answers are plain data: ids of types
//! and symbols stay valid for the life of the snapshot.
use super::channel::Channel;
use super::nodes::NodeTable;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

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
}

#[derive(Deserialize, Clone, Debug)]
pub struct Signature {
    pub id: u64,
    #[serde(default)]
    pub declaration: Option<String>,
}

pub struct Project {
    pub id: String,
    pub root_dir: Option<String>,
    pub options: Value,
}

pub struct Server {
    pub channel: Channel,
    snapshot: u64,
    /// The tsconfig of the project loaded last, closed when the next one is loaded.
    opened: Option<String>,
    /// Files the server has read, with what they looked like then: a file changed since is read again.
    read: HashMap<String, Option<Stamp>>,
    /// When the last project began to load: a file written after that may have been read before the write.
    loading_since: std::time::SystemTime,
}

/// When a file was last written and its length.
type Stamp = (std::time::SystemTime, u64);

fn stamp(path: &str) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

impl Server {
    pub fn start(executable: &Path, directory: &Path) -> Result<Server, String> {
        let mut channel = Channel::start(executable, directory).map_err(|error| format!("cannot start {}: {error}", executable.display()))?;
        channel.request("initialize", b"null")?;
        Ok(Server { channel, snapshot: 0, opened: None, read: HashMap::new(), loading_since: std::time::SystemTime::now() })
    }

    fn ask(&mut self, method: &str, parameters: Value) -> Result<Value, String> {
        let body = self.channel.request(method, parameters.to_string().as_bytes())?;
        if body.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&body).map_err(|error| format!("{method}: {error}"))
    }

    fn read<T: for<'de> Deserialize<'de>>(&mut self, method: &str, parameters: Value) -> Result<T, String> {
        let body = self.channel.request(method, parameters.to_string().as_bytes())?;
        serde_json::from_slice(if body.is_empty() { b"null" } else { &body }).map_err(|error| format!("{method}: {error}"))
    }

    /// A new snapshot of the server's projects. The one before is released: the server keeps a snapshot's
    /// programs and types until then.
    fn update(&mut self, parameters: Value) -> Result<Value, String> {
        let answer = self.ask("updateSnapshot", parameters)?;
        let snapshot = answer["snapshot"].as_u64().ok_or("no snapshot")?;
        if self.snapshot != 0 {
            self.ask("release", json!({ "snapshot": self.snapshot }))?;
        }
        self.snapshot = snapshot;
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
        if self.opened.as_deref() == Some(tsconfig) {
            self.update(json!({ "closeProjects": [tsconfig] }))?;
            self.opened = None;
        }
        let closed: Vec<String> = self.opened.take().into_iter().collect();
        let (changed, deleted) = self.changed_files();
        let changes = json!({ "changed": changed, "deleted": deleted });
        let answer = self.update(json!({ "openProjects": [tsconfig], "closeProjects": closed, "fileChanges": changes }))?;
        self.opened = Some(tsconfig.to_string());
        let project = answer["projects"]
            .as_array()
            .and_then(|projects| projects.iter().find(|project| project["configFileName"] == tsconfig))
            .ok_or_else(|| format!("{tsconfig} is not among the opened projects"))?;
        Ok(Project {
            id: project["id"].as_str().unwrap_or_default().to_string(),
            root_dir: project["compilerOptions"]["rootDir"].as_str().map(String::from),
            options: project["compilerOptions"].clone(),
        })
    }

    /// Has the compiler collect its garbage and hand freed memory back to the system, keeping its parsed files.
    /// Its heap profile is the one request that collects first; the profile itself is thrown away.
    pub fn free_memory(&mut self) -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("nitpicker-typed-heap-{}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let asked = self.ask("saveHeapProfile", json!({ "dir": folder.to_string_lossy() }));
        let removed = std::fs::remove_dir_all(&folder).map_err(|error| error.to_string());
        asked.and(removed).map(|_| ())
    }

    /// The files of the program. They and the tsconfig are remembered as read, so that a later project
    /// on this server sees a file that changed in between.
    pub fn source_file_names(&mut self, project: &Project, tsconfig: &str) -> Result<Vec<String>, String> {
        let files: Vec<String> = self.read("getSourceFileNames", json!({ "snapshot": self.snapshot, "project": project.id }))?;
        for path in files.iter().map(String::as_str).chain([tsconfig]) {
            if !self.read.contains_key(path) {
                let seen = stamp(path).map(|(written, length)| if written >= self.loading_since { (std::time::UNIX_EPOCH, u64::MAX) } else { (written, length) });
                self.read.insert(path.to_string(), seen);
            }
        }
        Ok(files)
    }

    /// Files read before that changed or went away since, each forgotten until a program reads it again.
    fn changed_files(&mut self) -> (Vec<String>, Vec<String>) {
        let mut changed = Vec::new();
        let mut deleted = Vec::new();
        self.read.retain(|path, then| {
            let now = stamp(path);
            if now == *then {
                return true;
            }
            if now.is_some() { changed.push(path.clone()) } else { deleted.push(path.clone()) }
            false
        });
        changed.sort();
        deleted.sort();
        (changed, deleted)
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
        let payloads: Vec<Vec<u8>> = parameters
            .into_iter()
            .map(|mut parameters| {
                parameters["snapshot"] = json!(self.snapshot);
                parameters["project"] = json!(project.id);
                parameters.to_string().into_bytes()
            })
            .collect();
        self.channel
            .request_many(method, &payloads)?
            .iter()
            .map(|body| serde_json::from_slice(if body.is_empty() { b"null" } else { body }).map_err(|error| format!("{method}: {error}")))
            .collect()
    }

    /// Any other method of the server, for questions that have no wrapper yet.
    pub fn raw(&mut self, project: &Project, method: &str, mut parameters: Value) -> Result<Value, String> {
        parameters["snapshot"] = json!(self.snapshot);
        parameters["project"] = json!(project.id);
        self.ask(method, parameters)
    }
}
