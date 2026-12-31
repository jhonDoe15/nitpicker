//! Options and props that no real caller passes. The Node side decides which files belong to the project and
//! what role each has; the engine walks the compiler's trees and asks the compiler for symbols and types. The
//! result is the registry of targets with their members and the references found, as plain data; the Node
//! side turns it into findings.
mod element_types;
mod given;
mod holders;
mod imports;
mod loads;
mod markers;
mod methods;
mod origins;
mod outside;
mod packages;
mod paths;
mod placement;
mod reads;
mod references;
mod resolve;
mod sites;
mod syntax;
mod taken;
mod targets;
mod uses;

use crate::typescript::typed::sources::is_declaration_file;
use crate::typescript::types::nodes::{NodeTable, ROOT, parse_handle};
use crate::typescript::types::session::Session;
use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use syntax::Passes;

#[derive(Deserialize, Serialize)]
pub struct FileInput {
    pub role: String,
    #[serde(default, rename = "packageDir")]
    pub package_dir: Option<String>,
    pub ownable: bool,
}

/// What the Node side knows about the project: whether components count, and each root file's role.
#[derive(Deserialize, Serialize)]
pub struct Input {
    pub react: bool,
    pub files: HashMap<String, FileInput>,
}

/// Whether the file declares a component with props or a function with options, as its tree alone tells.
pub fn is_checkable(table: &NodeTable, file: &str, react: bool) -> bool {
    syntax::candidates_of(table, ROOT).iter().any(|candidate| {
        let parameters = table.listed(candidate.function, "parameters");
        if syntax::is_component_candidate(&candidate.name, file, react) {
            return !parameters.is_empty();
        }
        let is_options = |parameter: &u32| syntax::is_options_parameter(table, *parameter);
        parameters.iter().any(is_options)
    })
}

#[derive(Serialize, Clone, Debug)]
pub struct Reference {
    pub kind: &'static str,
    pub passes: Option<Passes>,
    pub role: String,
    #[serde(rename = "packageDir")]
    pub package_dir: Option<String>,
}

#[derive(Serialize)]
pub struct Member {
    pub name: String,
    #[serde(rename = "fileName")]
    pub file_name: String,
    pub line: u32,
    /// A prop that no code reads, neither the component nor what is around it.
    pub unread: bool,
    #[serde(skip)]
    pub declaration: String,
}

#[derive(Serialize)]
pub struct Target {
    pub name: String,
    #[serde(rename = "fileName")]
    pub file_name: String,
    pub kind: &'static str,
    pub index: usize,
    pub members: Vec<Member>,
    pub refs: Vec<Reference>,
}

#[derive(Serialize, Default)]
pub struct Registry {
    pub targets: Vec<Target>,
    pub cloned: Vec<Reference>,
    #[serde(skip)]
    by_declaration: FxHashMap<String, usize>,
    #[serde(skip)]
    names: FxHashSet<String>,
    #[serde(skip)]
    outside: outside::OutsideReads,
}

pub struct Analysis<'a> {
    pub session: &'a mut Session,
    pub input: &'a Input,
    /// Root files of the program that are not declarations, in program order.
    pub files: Vec<String>,
    /// The files among them whose declarations are checked.
    pub owned: HashSet<String>,
    pub registry: Registry,
    imports: imports::Imports,
}

impl Analysis<'_> {
    pub fn table(&mut self, path: &str) -> Result<Arc<NodeTable>, String> {
        self.session.table(path)
    }
}

/// The node a declaration handle names, with the tree it is in.
pub fn declared(analysis: &mut Analysis, handle: &str) -> Result<(Arc<NodeTable>, u32), String> {
    let (index, _, path) = parse_handle(handle).ok_or_else(|| format!("unexpected node handle {handle}"))?;
    Ok((analysis.table(path)?, index))
}

fn is_generated(table: &NodeTable) -> bool {
    static MARKER: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(r"(?i)@generated|auto-?generated|generated (?:by|from|file)|do not (?:edit|modify)")
            .expect("pattern")
    });
    let source = table.source();
    MARKER.is_match(source.slice(0, source.units().min(1000)))
}

pub fn check(session: &mut Session, input: &Input) -> Result<Registry, String> {
    let files: Vec<String> = session
        .files
        .iter()
        .filter(|name| input.files.contains_key(*name) && !is_declaration_file(name))
        .cloned()
        .collect();
    let mut analysis = Analysis {
        session,
        input,
        files,
        owned: HashSet::new(),
        registry: Registry::default(),
        imports: imports::Imports::default(),
    };
    for name in analysis.files.clone() {
        if input.files[&name].ownable && !is_generated(&*analysis.table(&name)?) {
            analysis.owned.insert(name);
        }
    }
    targets::collect(&mut analysis)?;
    if analysis.registry.targets.is_empty() {
        return Ok(analysis.registry);
    }
    targets::register_wrapper_aliases(&mut analysis)?;
    references::collect(&mut analysis)?;
    outside::settle_element_reads(&mut analysis)?;
    outside::settle(&mut analysis)?;
    let written = serde_json::to_string(&analysis.registry).map_err(|error| error.to_string())?;
    if written.contains('\u{FFFD}') {
        return Err("a name is not valid Unicode".to_string());
    }
    Ok(analysis.registry)
}
