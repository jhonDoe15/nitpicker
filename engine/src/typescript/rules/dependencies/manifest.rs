//! `nearestManifest` (`package-manifest.mts`): the closest `package.json` that lists dependencies.
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

const DEVELOPMENT_SECTION: &str = "devDependencies";
const DEPENDENCY_SECTIONS: [&str; 4] = [
    "dependencies",
    DEVELOPMENT_SECTION,
    "peerDependencies",
    "optionalDependencies",
];

pub struct Manifest {
    pub folder: PathBuf,
    value: Map<String, Value>,
}

impl Manifest {
    fn entries_of(&self, sections: impl Iterator<Item = &'static str>) -> impl Iterator<Item = (&String, &Value)> {
        sections
            .filter_map(|section| self.value.get(section).and_then(Value::as_object))
            .flatten()
    }

    /// The names and versions of every section, a name once for each section that lists it.
    pub fn dependencies(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.entries_of(DEPENDENCY_SECTIONS.into_iter())
    }

    /// The version of a dependency that is there where the package is installed; the last section that names it wins.
    pub fn runtime_version(&self, name: &str) -> Option<&Value> {
        let sections = DEPENDENCY_SECTIONS
            .into_iter()
            .filter(|section| *section != DEVELOPMENT_SECTION);
        self.entries_of(sections)
            .filter(|(found, _)| *found == name)
            .last()
            .map(|(_, version)| version)
    }

    pub fn is_module(&self) -> bool {
        self.value.get("type").and_then(Value::as_str) == Some("module")
    }
}

/// `Some(None)` for a file that is no JSON object, which ends the search.
fn manifest_at(folder: &Path) -> Option<Option<Manifest>> {
    let text = crate::engine::encoding::read_typescript(&folder.join("package.json")).ok()?;
    let Ok(Value::Object(value)) = serde_json::from_str::<Value>(&text) else {
        return Some(None);
    };
    DEPENDENCY_SECTIONS
        .iter()
        .any(|section| value.contains_key(*section))
        .then(|| {
            Some(Manifest {
                folder: folder.to_path_buf(),
                value,
            })
        })
}

pub fn nearest_manifest(folder: &Path) -> Option<Manifest> {
    folder.ancestors().find_map(manifest_at)?
}

/// The closest manifest above a file, whose path may be relative.
pub fn manifest_of(file: &str) -> Option<Manifest> {
    let absolute = std::path::absolute(file).ok()?;
    nearest_manifest(absolute.parent()?)
}
