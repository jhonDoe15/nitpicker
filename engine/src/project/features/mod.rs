//! Which part of a project a file belongs to: a feature, the code that features share, or neither, read from the
//! folders above it as `shared/rules/features/feature-roles.mts` reads them.
mod face;
#[cfg(test)]
mod tests;
pub mod typescript;
pub mod usage;

use super::glob::Globs;
pub use face::Face;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

const SHARED_ROOTS: [&str; 1] = ["**/shared"];
const FEATURE_ROOTS: [&str; 1] = ["**/features"];

/// A feature as one of its files belongs to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// The folder that stands for the feature, which is another one than the file's when the project names an alias.
    pub directory: String,
    pub name: String,
    /// Whether other features may import the file.
    pub is_public: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Role {
    Shared,
    Other,
    Feature(Feature),
}

impl Role {
    pub fn feature(&self) -> Option<&Feature> {
        match self {
            Role::Feature(feature) => Some(feature),
            _ => None,
        }
    }
}

/// The folders of features and of shared code, as the `layout` of a policy names them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FeatureLayout {
    pub shared_roots: Option<Vec<String>>,
    pub feature_roots: Option<Vec<String>>,
    /// Whether a shared folder inside a feature is shared code. It is by default when the project names its own.
    pub shared_inside_features: Option<bool>,
    pub not_features: Vec<String>,
    pub not_feature_folders: Vec<String>,
    pub aliases: HashMap<String, String>,
}

impl FeatureLayout {
    pub fn read(layout: &Value) -> Result<FeatureLayout, String> {
        if layout.is_null() {
            return Ok(FeatureLayout::default());
        }
        FeatureLayout::deserialize(layout).map_err(|problem| format!("the layout has an unexpected value: {problem}"))
    }
}

/// What a folder is to the files below it.
#[derive(Clone, Copy)]
struct Folder {
    holds_shared: bool,
    holds_features: bool,
}

pub struct Roles {
    face: Face,
    shared: Globs,
    features: Globs,
    shared_inside_features: bool,
    not_features: HashSet<String>,
    not_feature_folders: HashSet<String>,
    aliases: HashMap<String, String>,
    folders: Mutex<HashMap<String, Folder>>,
}

fn globs(named: Option<&Vec<String>>, default: &[&str]) -> Result<Globs, String> {
    named.map_or_else(|| Globs::new(default), |named| Globs::new(named))
}

impl Roles {
    pub fn new(layout: &FeatureLayout, face: Face) -> Result<Roles, String> {
        Ok(Roles {
            face,
            shared: globs(layout.shared_roots.as_ref(), &SHARED_ROOTS)?,
            features: globs(layout.feature_roots.as_ref(), &FEATURE_ROOTS)?,
            shared_inside_features: layout.shared_inside_features.unwrap_or(layout.shared_roots.is_some()),
            not_features: layout.not_features.iter().cloned().collect(),
            not_feature_folders: layout.not_feature_folders.iter().cloned().collect(),
            aliases: layout.aliases.clone(),
            folders: Mutex::default(),
        })
    }

    fn folder(&self, folder: &str) -> Folder {
        let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = folders.get(folder) {
            return *known;
        }
        let found = Folder {
            holds_shared: self.shared.is_match(folder),
            holds_features: self.features.is_match(folder),
        };
        folders.insert(folder.to_string(), found);
        found
    }

    /// The outermost shared folder the file is in.
    pub fn shared_folder<'f>(&self, file: &'f str) -> Option<&'f str> {
        file.match_indices('/')
            .map(|(at, _)| &file[..at])
            .find(|folder| self.folder(folder).holds_shared)
    }

    /// The innermost feature's folder that the file is in.
    fn feature_folder<'f>(&self, file: &'f str) -> Option<(&'f str, &'f str)> {
        let slashes: Vec<usize> = file.match_indices('/').map(|(at, _)| at).collect();
        slashes
            .windows(2)
            .rev()
            .map(|ends| (&file[..ends[1]], &file[ends[0] + 1..ends[1]], &file[..ends[0]]))
            .find(|(folder, name, parent)| {
                !self.not_features.contains(*name)
                    && !self.not_feature_folders.contains(*folder)
                    && self.folder(parent).holds_features
            })
            .map(|(folder, name, _)| (folder, name))
    }

    pub fn of(&self, file: &str) -> Role {
        let file = self.face.place(file);
        let feature = self.feature_folder(&file);
        let is_shared = self.shared_folder(&file).is_some_and(|shared| {
            self.shared_inside_features || feature.is_none_or(|(folder, _)| shared.len() <= folder.len())
        });
        match feature {
            _ if is_shared => Role::Shared,
            None => Role::Other,
            Some((folder, name)) => Role::Feature(Feature {
                directory: self.aliases.get(folder).map_or(folder, String::as_str).to_string(),
                name: name.to_string(),
                is_public: self.face.is_public(&file[folder.len() + 1..]),
            }),
        }
    }

    /// How a message names what the feature exposes.
    pub fn face_of(&self, feature: &Feature) -> String {
        self.face.describe(&feature.directory)
    }
}
