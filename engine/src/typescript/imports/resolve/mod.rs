//! Module names resolved the way enhanced-resolve does under the dependency-cruiser configuration nitpicker owns:
//! symlinks are not followed, `exports` fields are not read, `main` is the only main field, `index` the only main
//! file, and module folders are `node_modules` then `node_modules/@types` in the issuer folder and every folder above
//! it. Bare names first go through the tsconfig path mapping the way tsconfig-paths-webpack-plugin applies it. Every
//! answer is either the file enhanced-resolve finds or no answer at all, so the caller resolves the rest itself.
mod files;
mod modules;

use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

/// One resolution step: `Ok(Some)` found, `Ok(None)` enhanced-resolve finds nothing there, `Err` the engine cannot
/// tell what enhanced-resolve does (a description file that does not parse, a name the mapping treats specially).
type Step = Result<Option<PathBuf>, ()>;

/// One tsconfig `paths` entry, with its targets already absolute, in the order tsconfig-paths tries them.
#[derive(Clone, Deserialize)]
pub struct Mapping {
    pattern: String,
    paths: Vec<String>,
}

/// `[{"pattern": "...", "paths": ["/abs/..."]}]`, as `getAbsoluteMappingEntries` of tsconfig-paths returns it.
pub(super) fn mappings(text: &str) -> Vec<Mapping> {
    let parsed: Value = serde_json::from_str(text).expect("tsconfig path mapping JSON");
    let entries = parsed.as_array().expect("tsconfig path mapping list");
    entries
        .iter()
        .map(|entry| Mapping {
            pattern: entry["pattern"].as_str().expect("mapping pattern").to_string(),
            paths: entry["paths"]
                .as_array()
                .expect("mapping paths")
                .iter()
                .map(|path| path.as_str().expect("mapping path").to_string())
                .collect(),
        })
        .collect()
}

pub struct Resolver {
    extensions: Vec<String>,
    /// `None`: bare names are left to the caller. `Some(empty)`: no tsconfig path plugin, node_modules lookup only.
    mapping: Option<Vec<Mapping>>,
    descriptions: Mutex<HashMap<PathBuf, files::Description>>,
    answers: Mutex<HashMap<(PathBuf, String), Answer>>,
}

/// What enhanced-resolve does with one name: finds this file, finds nothing, or something the engine cannot tell.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Found(String),
    Missing,
    Unknown,
}

impl Resolver {
    pub fn new(extensions: Vec<String>, mapping: Option<Vec<Mapping>>) -> Self {
        Resolver {
            extensions,
            mapping,
            descriptions: Mutex::default(),
            answers: Mutex::default(),
        }
    }

    /// What enhanced-resolve finds for `specifier` from `dir`.
    pub fn answer(&self, dir: &Path, specifier: &str) -> Answer {
        let key = (dir.to_path_buf(), specifier.to_string());
        if let Some(answer) = self.answers.lock().expect("answers").get(&key) {
            return answer.clone();
        }
        let queried = dir.to_str().is_none_or(|text| text.contains('?'));
        let answer = match if queried { Err(()) } else { self.lookup(dir, specifier) } {
            Ok(Some(file)) => match file.to_str() {
                Some(file) if !file.contains('?') => Answer::Found(file.to_string()),
                _ => Answer::Unknown,
            },
            Ok(None) => Answer::Missing,
            Err(()) => Answer::Unknown,
        };
        self.answers.lock().expect("answers").insert(key, answer.clone());
        answer
    }

    /// The file enhanced-resolve finds for `specifier` from `dir`, or `None` when the caller has to resolve it.
    #[cfg(test)]
    pub(super) fn resolve(&self, dir: &Path, specifier: &str) -> Option<String> {
        match self.answer(dir, specifier) {
            Answer::Found(file) => Some(file),
            _ => None,
        }
    }

    fn lookup(&self, dir: &Path, specifier: &str) -> Step {
        if specifier.is_empty() || specifier.ends_with('/') || specifier.contains(['?', '#', '!', '\\', '\0']) {
            return Err(());
        }
        if !self.described(dir) {
            return Err(());
        }
        if specifier.starts_with("./") || specifier.starts_with("../") {
            return self.file_or_directory(&normalized(&dir.join(specifier)), None, 0);
        }
        if specifier.starts_with('.') || specifier.starts_with('/') || specifier.contains(':') {
            return Err(());
        }
        match &self.mapping {
            Some(mapping) => self.module(dir, specifier, mapping),
            None => Err(()),
        }
    }
}

/// Folds `.` and `..` lexically, the way enhanced-resolve joins paths; the file system is never consulted.
fn normalized(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                folded.pop();
            }
            other => folded.push(other.as_os_str()),
        }
    }
    folded
}

fn with_extension(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(extension);
    PathBuf::from(name)
}

#[cfg(test)]
mod module_tests;
#[cfg(test)]
mod relative_tests;
