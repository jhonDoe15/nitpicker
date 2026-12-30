pub mod command;
mod findings;
mod group;
mod languages;
mod lookup;
mod names;
mod reach;
mod row;
mod tokens;

use crate::near::units::Unit;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub use findings::findings;
pub use group::{Group, groups};
pub use lookup::{Match, matches};
pub use reach::{Answer, Modules, Reach};
pub use row::{Row, rows, rows_of_copies};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
    Public,
    Package,
    Restricted,
    #[default]
    File,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Traits {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub generic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not", rename = "async")]
    pub is_async: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub generator: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub instance: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub identity: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wired: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub variant: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Declared {
    pub unit: String,
    pub line: u32,
    pub name: String,
    pub visibility: Visibility,
    pub exported_as: Vec<String>,
    pub owner: Option<String>,
    pub traits: Traits,
    pub extra: String,
}

#[derive(Debug, Default)]
pub struct Source {
    pub file: String,
    pub text: String,
    pub space: String,
    pub origins: HashMap<String, String>,
    /// The specifier and the exported name of each name the file imports, where the units leave them out.
    pub imported: HashMap<String, String>,
    pub language: &'static str,
    pub members: HashSet<String>,
    pub imports: BTreeSet<String>,
    pub modules: HashMap<String, Visibility>,
    pub unresolved: bool,
    pub test: bool,
    pub runs: bool,
    pub exported: HashSet<String>,
    pub suffix: Option<String>,
    pub reexports: Vec<Reexport>,
    pub units: Vec<(Arc<Unit>, Declared)>,
    pub others: Vec<Arc<Unit>>,
}

#[derive(Debug, Clone)]
pub struct Reexport {
    pub target: String,
    pub names: Option<Vec<(String, String)>>,
}

pub struct Index {
    pub language: String,
    pub sources: Vec<Source>,
    pub hand_backs: Vec<serde_json::Value>,
}
