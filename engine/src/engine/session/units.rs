use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What a unit is expected to read: the bytes of its sources and of its class path, and the class path entries it
/// names, which the session keeps while the unit waits or runs.
#[derive(Default, Clone)]
pub struct Estimate {
    pub source_bytes: u64,
    pub classpath_bytes: u64,
    pub entries: HashSet<PathBuf>,
    pub provides: Option<String>,
    pub after: Vec<String>,
}

/// What a served unit reports: the line its own command prints, the files it read and the time of each part.
#[derive(Default)]
pub struct Served {
    pub line: String,
    pub files: usize,
    pub parts: Vec<(String, u64)>,
}

/// A kind of unit a session serves: requests named `<id>.<suffix>` in the inbox.
pub trait Units: Sync {
    fn suffix(&self) -> &'static str;
    /// Refuses what the session's command line may not hold for this kind.
    fn check(&self) -> Result<(), String>;
    fn estimate(&self, request: &Path) -> Estimate;
    /// Serves one request; a stop or a panic becomes a failed answer, which the caller turns into a call of its own.
    fn serve(&self, request: &Path) -> Served;
    /// Keeps what units share (the class path entries) between units from now on.
    fn keep(&self);
    /// Drops what is kept and no unit in `named` needs, used longest ago first, until about `free` bytes are dropped:
    /// the count and the bytes dropped.
    fn evict(&self, named: &HashSet<PathBuf>, free: u64) -> (usize, u64);
    /// The members this kind adds to the counters of what is kept.
    fn store(&self) -> serde_json::Value;
    /// What is kept, as one line for stderr; empty when there is nothing to say.
    fn store_line(&self) -> String;
    /// The classes read so far by the whole process.
    fn classes_read(&self) -> u64;
    /// The build phase of this kind, once every request is answered and the build has said it is over, with the text
    /// of the `finish` file.
    fn finish(&self, _plan: &str) -> Result<(), String> {
        Ok(())
    }
}

pub type Kinds = &'static [&'static dyn Units];

pub fn store(kinds: Kinds) -> serde_json::Value {
    let members = kinds.iter().filter_map(|units| match units.store() {
        serde_json::Value::Object(members) => Some(members),
        _ => None,
    });
    serde_json::Value::Object(members.flatten().collect())
}

pub fn classes_read(kinds: Kinds) -> u64 {
    kinds.iter().map(|units| units.classes_read()).sum()
}
