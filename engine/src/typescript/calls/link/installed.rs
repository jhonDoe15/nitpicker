use super::exports::package_of;
use crate::typescript::resolve::is_builtin;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const KINDS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];

/// Which packages can be reached from which folder, each folder and manifest read once for a command.
#[derive(Default)]
pub(super) struct Installed {
    declared: RefCell<HashMap<PathBuf, HashSet<String>>>,
    reached: RefCell<HashMap<String, HashMap<PathBuf, bool>>>,
}

impl Installed {
    pub(super) fn holds(&self, source: &str, containing: &Path) -> bool {
        is_builtin(source) || self.reaches(&package_of(source), containing)
    }

    fn reaches(&self, name: &str, containing: &Path) -> bool {
        let mut reached = self.reached.borrow_mut();
        let known = reached.entry(name.to_string()).or_default();
        let mut passed = Vec::new();
        let mut answer = false;
        for folder in containing.ancestors().skip(1) {
            if let Some(&found) = known.get(folder) {
                answer = found;
                break;
            }
            passed.push(folder.to_path_buf());
            if self.here(name, folder) {
                answer = true;
                break;
            }
        }
        known.extend(passed.into_iter().map(|folder| (folder, answer)));
        answer
    }

    fn here(&self, name: &str, folder: &Path) -> bool {
        let outside = |found: PathBuf| found.components().any(|part| part.as_os_str() == "node_modules");
        folder.join("node_modules").join(name).canonicalize().is_ok_and(outside)
            || self
                .declared
                .borrow_mut()
                .entry(folder.to_path_buf())
                .or_insert_with(|| declared_in(folder))
                .contains(name)
    }
}

/// The dependencies of a folder's manifest that are not other folders of the project, whose calls are not those of
/// a library.
fn declared_in(folder: &Path) -> HashSet<String> {
    let Ok(text) = std::fs::read_to_string(folder.join("package.json")) else {
        return HashSet::new();
    };
    let Ok(manifest) = serde_json::from_str::<Value>(&text) else {
        return HashSet::new();
    };
    KINDS
        .iter()
        .filter_map(|kind| manifest[*kind].as_object())
        .flatten()
        .filter(|(_, version)| !local_version(version))
        .map(|(name, _)| name.clone())
        .collect()
}

fn local_version(version: &Value) -> bool {
    let version = version.as_str().unwrap_or_default();
    ["workspace:", "file:", "link:", "portal:"]
        .iter()
        .any(|scheme| version.starts_with(scheme))
}

#[cfg(test)]
mod tests {
    use super::Installed;

    #[test]
    fn answers_again_without_reading_the_manifest() {
        let root = std::env::temp_dir().join(format!("nitpicker-installed-{}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        let manifest = root.join("package.json");
        std::fs::write(&manifest, r#"{"dependencies":{"a":"1"}}"#).unwrap();
        let installed = Installed::default();
        let first = installed.holds("a", &root.join("src/one.ts"));
        std::fs::remove_file(&manifest).unwrap();
        let again = installed.holds("a", &root.join("src/two.ts"));
        std::fs::remove_dir_all(&root).unwrap();
        assert!(first && again);
    }
}
