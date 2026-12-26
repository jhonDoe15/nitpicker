//! Which packages the files of a program belong to.
use crate::typescript::calls::link::exports::package_of;
use crate::typescript::rules::effects::packages::package_from_path;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

/// The package a module specifier names, with the scope that `@types` folds into one name.
pub(super) fn named(specifier: &str) -> String {
    unfolded(&package_of(specifier))
}

fn unfolded(name: &str) -> String {
    match name.split_once("__") {
        Some((scope, rest)) if !name.starts_with('@') && !scope.is_empty() => format!("@{scope}/{rest}"),
        _ => name.to_string(),
    }
}

/// The folder name of a package's types in `node_modules/@types`.
pub(super) fn types_folder(name: &str) -> String {
    match name.strip_prefix('@').and_then(|scoped| scoped.split_once('/')) {
        Some((scope, rest)) => format!("{scope}__{rest}"),
        None => name.to_string(),
    }
}

/// The package of a file: the one its last `node_modules` folder names, else the one of the nearest manifest.
#[derive(Default)]
pub(super) struct Homes(HashMap<PathBuf, Option<String>>);

impl Homes {
    pub fn of(&mut self, file: &str) -> Option<String> {
        match package_from_path(file) {
            Some(name) => Some(unfolded(&name)),
            None => self.of_folder(Path::new(file).parent()?),
        }
    }

    pub fn of_folder(&mut self, folder: &Path) -> Option<String> {
        if let Some(known) = self.0.get(folder) {
            return known.clone();
        }
        let manifest = crate::engine::encoding::read_typescript(folder.join("package.json")).ok();
        let name = manifest
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|json| json["name"].as_str().map(String::from));
        let found = name.or_else(|| folder.parent().and_then(|parent| self.of_folder(parent)));
        self.0.insert(folder.to_path_buf(), found.clone());
        found
    }
}

const DEPENDENCIES: [&str; 3] = ["dependencies", "peerDependencies", "optionalDependencies"];

/// The packages each manifest of this run names. A run checks one unchanging tree, so they stay as they are.
static NAMED: LazyLock<Mutex<HashMap<PathBuf, Arc<Vec<String>>>>> = LazyLock::new(Mutex::default);

fn dependencies(folder: &Path, groups: &[&str]) -> Vec<String> {
    let text = crate::engine::encoding::read_typescript(folder.join("package.json")).unwrap_or_default();
    let manifest: Value = serde_json::from_str(&text).unwrap_or_default();
    groups
        .iter()
        .filter_map(|group| manifest[*group].as_object())
        .flat_map(|group| group.keys().cloned())
        .collect()
}

fn known_dependencies(folder: &Path) -> Arc<Vec<String>> {
    let known = NAMED.lock().ok().and_then(|named| named.get(folder).cloned());
    known.unwrap_or_else(|| {
        let read = Arc::new(dependencies(folder, &DEPENDENCIES));
        if let Ok(mut named) = NAMED.lock() {
            named.insert(folder.to_path_buf(), read.clone());
        }
        read
    })
}

/// The folders a package is installed in, as seen from this one: itself and its types.
fn installed(from: &Path, name: &str) -> impl Iterator<Item = PathBuf> {
    let names = [name.to_string(), format!("@types/{}", types_folder(name))];
    names.into_iter().filter_map(|name| {
        from.ancestors()
            .find_map(|parent| parent.join("node_modules").join(&name).canonicalize().ok())
    })
}

/// Whether the package is a linked one of the repository that offers no command, so that its sources are loaded from
/// where it is used, as those of test helpers are.
fn is_linked_library(place: &Path) -> bool {
    let read = || {
        crate::engine::encoding::read_typescript(place.join("package.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    };
    !place.components().any(|part| part.as_os_str() == "node_modules")
        && read().is_some_and(|manifest| manifest["bin"].is_null())
}

/// The packages the manifest in `folder` names, and all that those need in turn: a guess at what the package loads,
/// made without opening it. Installed development packages and tools count by themselves only, since few of them are
/// imported.
pub(super) fn depended_on(folder: &Path) -> HashSet<String> {
    let plain = |name: &String| unfolded(name.strip_prefix("@types/").unwrap_or(name));
    let mut found: HashSet<String> = dependencies(folder, &["devDependencies"]).iter().map(plain).collect();
    let mut pending = vec![folder.to_path_buf()];
    pending.extend(
        found
            .iter()
            .flat_map(|name| installed(folder, name))
            .filter(|place| is_linked_library(place)),
    );
    let mut seen: HashSet<PathBuf> = pending.iter().cloned().collect();
    while let Some(from) = pending.pop() {
        for name in known_dependencies(&from).iter().map(plain) {
            pending.extend(installed(&from, &name).filter(|place| seen.insert(place.clone())));
            found.insert(name);
        }
    }
    found
}

/// The packages a specifier written in `folder` can stand for: its own name and the name of the folder that is
/// linked there. None when nothing is installed under it, so nothing says which files it is about.
pub(super) fn candidates(specifier: &str, folder: &Path, homes: &mut Homes) -> Option<HashSet<String>> {
    let name = named(specifier);
    let mut found = HashSet::new();
    for parent in folder.ancestors() {
        let modules = parent.join("node_modules");
        for installed in [modules.join(&name), modules.join("@types").join(types_folder(&name))] {
            if let Ok(real) = installed.canonicalize() {
                found.extend(homes.of(&format!("{}/package.json", real.to_string_lossy().replace('\\', "/"))));
                found.insert(name.clone());
            }
        }
    }
    (!found.is_empty()).then_some(found)
}
