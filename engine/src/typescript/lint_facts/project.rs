//! The project that a lint is about, as the caller describes it once in a file for the whole run.
use super::packages::libraries::Libraries;
use super::timeouts::Timeouts;
use crate::typescript::js_regex::JsRegex;
use crate::typescript::runner::known::Known;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::to_posix;
use crate::typescript::runner::policy::Policy;
use regex::Regex;
use rustc_hash::FxHashSet;
use serde::Deserialize;
use serde_json::Value;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock, OnceLock};

static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[cm]?[jt]sx?$").expect("pattern"));

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    root: PathBuf,
    /// The folder that the reported paths of the files start in, when that is not the root.
    base: Option<PathBuf>,
    policy: Option<PathBuf>,
    /// The files of the repository around the project, one absolute path on each line.
    listing: PathBuf,
    /// The files the test runner loads before the tests, relative to the root.
    setup_files: Vec<String>,
    timeouts: Timeouts,
    libraries: Libraries,
}

pub struct Project {
    /// The file that describes it.
    pub described_at: String,
    pub root: PathBuf,
    base: PathBuf,
    pub policy: Policy,
    pub layout: Layout,
    listing: PathBuf,
    listed: OnceLock<FxHashSet<String>>,
    pub setup_files: Vec<String>,
    pub timeouts: Timeouts,
    pub libraries: Libraries,
    /// The pattern of a feature's contract, once a rule asks.
    pub contract: OnceLock<Regex>,
    /// The regular expressions of the project's own options; nothing for one the engine cannot read.
    pub patterns: Known<Option<Arc<JsRegex>>>,
    pub folders: super::casing::Folders,
    pub strategies: Known<&'static str>,
    pub manifests: super::packages::dependencies::Manifests,
}

/// The path without `.`, `..` and doubled separators, read from its text alone.
pub fn lexical(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut clean, part| {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other),
        }
        clean
    })
}

/// `path.relative` for two absolute paths, with `/` between the folders.
pub fn relative(from: &Path, to: &str) -> String {
    let from = from.to_string_lossy();
    let from: Vec<&str> = from.split('/').filter(|part| !part.is_empty()).collect();
    let to: Vec<&str> = to.split('/').filter(|part| !part.is_empty()).collect();
    let common = from.iter().zip(&to).take_while(|(left, right)| left == right).count();
    let up = std::iter::repeat_n("..", from.len() - common);
    up.chain(to[common..].iter().copied()).collect::<Vec<_>>().join("/")
}

impl Project {
    fn open(file: &str) -> Result<Project, String> {
        let text = std::fs::read_to_string(file).map_err(|problem| format!("cannot read {file}: {problem}"))?;
        let request: Request = serde_json::from_str(&text)
            .map_err(|problem| format!("the engine is older than this nitpicker: cannot read {file}: {problem}"))?;
        let policy = match &request.policy {
            Some(file) => Policy::read(file)?,
            None => Policy::default(),
        };
        Ok(Project {
            described_at: file.to_string(),
            layout: Layout::resolve(&policy, &request.root)?,
            base: request.base.unwrap_or_else(|| request.root.clone()),
            root: request.root,
            libraries: request.libraries.of_project(policy.at(&["libraries"])),
            policy,
            listing: request.listing,
            listed: OnceLock::new(),
            setup_files: request.setup_files,
            timeouts: request.timeouts,
            contract: OnceLock::new(),
            patterns: Known::default(),
            folders: Known::default(),
            strategies: Known::default(),
            manifests: Known::default(),
        })
    }

    /// The absolute path of a file by the path it is reported with.
    pub fn path_of(&self, reported: &str) -> String {
        to_posix(&lexical(&self.base.join(reported)).to_string_lossy()).into_owned()
    }

    /// The path from the project's root, with `..` for a file outside it.
    pub fn below_root(&self, file: &str) -> String {
        relative(&self.root, file)
    }

    fn listed(&self) -> &FxHashSet<String> {
        self.listed.get_or_init(|| {
            let text = std::fs::read_to_string(&self.listing).unwrap_or_default();
            text.lines()
                .filter(|file| CODE.is_match(file))
                .map(String::from)
                .collect()
        })
    }

    /// Whether the file is code of the repository around the project.
    pub fn lists(&self, file: &str) -> bool {
        self.listed().contains(file)
    }

    /// The code of the repository around the project, in no order.
    pub fn code_files(&self) -> impl Iterator<Item = &str> {
        self.listed().iter().map(String::as_str)
    }

    /// The path that the globs of a test runner are matched against: from the root, or for a file outside it from the
    /// nearest package or a folder with the name of one of the roots.
    pub fn runner_path(&self, file: &str) -> String {
        let below = self.below_root(file);
        if !below.starts_with("..") {
            return below;
        }
        let package = Path::new(file)
            .ancestors()
            .skip(1)
            .find(|folder| folder.join("package.json").exists());
        if let Some(package) = package {
            return relative(package, file);
        }
        let mut roots = self.layout.source_roots.iter().chain(&self.layout.test_roots);
        roots
            .find_map(|root| file.find(&format!("/{root}/")))
            .map_or(below, |at| file[at + 1..].to_string())
    }
}

static PROJECTS: LazyLock<Known<Result<Arc<Project>, String>>> = LazyLock::new(Known::default);

/// The project described in the file, read once in this process.
pub fn project_at(file: &str) -> Result<Arc<Project>, String> {
    PROJECTS.of(file, || Project::open(file).map(Arc::new))
}

/// `true` for a value that is exactly `true`.
pub fn is_true(value: Option<&Value>) -> bool {
    value == Some(&Value::Bool(true))
}
