//! The part all TypeScript runners share: the project they check, as nitpicker's request describes it. `Project` can
//! be used from several threads. A step takes its threads from rayon's pool of the process (`join`, `par_iter`), so
//! steps that run side by side and the files each of them walks share the same workers.
#![allow(dead_code, reason = "the runners that use this move here one by one")]
pub mod command;
pub mod known;
pub mod layout;
pub mod manifest;
pub mod policy;
#[cfg(test)]
mod tests;

use crate::pass::Opened;
use crate::project::exceptions::Exceptions;
use crate::project::rows::Report;
use known::Known;
use layout::Layout;
use layout::roots::PROJECT_ROOT;
use manifest::Manifest;
use policy::Policy;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// A check of a whole project that starts by reading its files one at a time.
pub trait Runner: Sync {
    /// Where the files are that it reads.
    fn files(&self) -> Vec<PathBuf>;
    /// Reads the file at this place of `files`, on any thread.
    fn read(&self, at: usize, file: &Opened);
    /// Adds what it finds, once every file is read.
    fn finish(self: Box<Self>, report: &mut Report) -> Result<(), String>;
}

/// The project's files as nitpicker lists them, without installed packages: relative to the project, sorted by code
/// units.
#[derive(Deserialize)]
struct Listing {
    all: Vec<String>,
    /// The files under each source and test root that exists. A root may be a repository of its own, whose files are
    /// not among `all`.
    roots: HashMap<String, Vec<String>>,
    /// The roots that the project does not have.
    missing: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub runner: String,
    pub analyzer: String,
    project_root: PathBuf,
    live_project_root: PathBuf,
    policy: Option<PathBuf>,
    files: PathBuf,
    /// The listing of the live project, for a runner that asks what it looks like, when that is another folder.
    live_files: Option<PathBuf>,
    #[serde(default)]
    facts: Map<String, Value>,
}

struct Root {
    listed: Vec<String>,
    code: OnceLock<Vec<String>>,
}

pub struct Project {
    /// The checkout that is checked.
    pub root: PathBuf,
    /// The project the checkout was made from, which findings and settings name.
    pub live_root: PathBuf,
    /// The folder of the request, for what a runner hands to another process.
    pub work: PathBuf,
    live: Option<Box<Project>>,
    pub policy: Arc<Policy>,
    pub layout: Arc<Layout>,
    /// Every listed file, code or not, without links and installed packages.
    pub files: Vec<String>,
    roots: HashMap<String, Option<Root>>,
    facts: Arc<Map<String, Value>>,
    texts: Known<Result<Arc<str>, String>>,
    manifests: Known<Option<Arc<Manifest>>>,
}

fn read_json<Read: DeserializeOwned>(file: &Path) -> Result<Read, String> {
    let shown = file.display();
    let text = std::fs::read_to_string(file).map_err(|problem| format!("cannot read {shown}: {problem}"))?;
    serde_json::from_str(&text)
        .map_err(|problem| format!("the engine is older than this nitpicker: cannot read {shown}: {problem}"))
}

impl Request {
    pub fn read(file: &Path) -> Result<Request, String> {
        read_json(file)
    }
}

impl Project {
    pub fn open(request: Request) -> Result<Project, String> {
        let policy = match &request.policy {
            Some(file) => Policy::read(file)?,
            None => Policy::default(),
        };
        let project = Project {
            layout: Arc::new(Layout::resolve(&policy, &request.project_root)?),
            root: request.project_root,
            live_root: request.live_project_root,
            work: request.files.parent().map(Path::to_path_buf).unwrap_or_default(),
            live: None,
            policy: Arc::new(policy),
            files: Vec::new(),
            roots: HashMap::new(),
            facts: Arc::new(request.facts),
            texts: Known::default(),
            manifests: Known::default(),
        };
        let live = request
            .live_files
            .map(|files| project.listed(&project.live_root, &files));
        Ok(Project {
            live: live.transpose()?.map(Box::new),
            ..project.listed(&project.root, &request.files)?
        })
    }

    /// This project with the files of a listing, read from another folder.
    fn listed(&self, root: &Path, files: &Path) -> Result<Project, String> {
        let listing: Listing = read_json(files)?;
        let found = listing.roots.into_iter().map(|(root, listed)| {
            let code = OnceLock::new();
            (root, Some(Root { listed, code }))
        });
        let missing = listing.missing.into_iter().map(|root| (root, None));
        Ok(Project {
            root: root.to_path_buf(),
            live_root: self.live_root.clone(),
            work: self.work.clone(),
            live: None,
            policy: self.policy.clone(),
            layout: self.layout.clone(),
            files: listing.all,
            roots: found.chain(missing).collect(),
            facts: self.facts.clone(),
            texts: Known::default(),
            manifests: Known::default(),
        })
    }

    /// The live project: what it looks like decides which rules a project has, so that the two sides of a change have
    /// the same ones.
    pub fn live(&self) -> &Project {
        self.live.as_deref().unwrap_or(self)
    }

    fn root_at(&self, root: &str) -> Option<&Root> {
        self.roots
            .get(root)
            .unwrap_or_else(|| crate::cli::fail(&format!("the request does not list the folder {root}")))
            .as_ref()
    }

    /// The roots that exist in the project, in the order given.
    pub fn existing_roots<'r>(&self, roots: &'r [String]) -> Vec<&'r str> {
        roots
            .iter()
            .map(String::as_str)
            .filter(|root| self.root_at(root).is_some())
            .collect()
    }

    /// Every listed file under a root, code or not.
    pub fn listed_under(&self, root: &str) -> &[String] {
        self.root_at(root).map_or(&[], |root| &root.listed)
    }

    fn is_code(&self, file: &str) -> bool {
        let layout = &self.layout;
        !layout.is_generated_path(file)
            && (layout.is_source_file(file) || layout.is_test_file(file))
            && !layout.is_excluded(file)
    }

    fn code_under(&self, root: &Root) -> Vec<String> {
        let mut code: Vec<String> = root.listed.iter().filter(|file| self.is_code(file)).cloned().collect();
        code.sort_by(|left, right| crate::project::by_code_units(left, right));
        code
    }

    /// The source and test files under those of the roots that exist, root by root, sorted within each.
    pub fn code_files(&self, roots: &[String]) -> Vec<&str> {
        let whole = roots.iter().any(|root| root == PROJECT_ROOT);
        let walked = if whole {
            vec![PROJECT_ROOT.to_string()]
        } else {
            layout::unique(roots.iter().cloned())
        };
        walked
            .iter()
            .filter_map(|root| self.root_at(root))
            .flat_map(|root| root.code.get_or_init(|| self.code_under(root)))
            .map(String::as_str)
            .collect()
    }

    /// The text of a file of the project, read once. Bytes that are no UTF-8 read as U+FFFD.
    pub fn text(&self, file: &str) -> Result<Arc<str>, String> {
        self.texts.of(file, || {
            std::fs::read(self.root.join(file))
                .map(|bytes| Arc::from(String::from_utf8_lossy(&bytes)))
                .map_err(|problem| format!("cannot read {file}: {problem}"))
        })
    }

    /// The manifests of a folder and the folders above it, nearest first, each file read once.
    pub fn manifests<'p>(&'p self, folder: &'p Path) -> impl Iterator<Item = Arc<Manifest>> + 'p {
        folder
            .ancestors()
            .filter_map(|folder| self.manifests.of(&folder.to_string_lossy(), || Manifest::read(folder)))
    }

    pub fn exceptions(&self) -> Result<Exceptions, String> {
        Exceptions::read(self.policy.at(&["exceptions"]))
    }

    /// `fact` for a value that is only given to a run it is for.
    pub fn given_fact<Fact: DeserializeOwned>(&self, name: &str) -> Result<Option<Fact>, String> {
        self.facts.contains_key(name).then(|| self.fact(name)).transpose()
    }

    /// A value only Node can work out, such as an evaluated config, by its name in the request.
    pub fn fact<Fact: DeserializeOwned>(&self, name: &str) -> Result<Fact, String> {
        let value = self
            .facts
            .get(name)
            .ok_or_else(|| format!("the engine is older than this nitpicker: the request has no {name}"))?;
        Fact::deserialize(value)
            .map_err(|problem| format!("the engine is older than this nitpicker: {name} has another form: {problem}"))
    }
}
