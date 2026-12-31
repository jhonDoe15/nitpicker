//! The `package.json` files around a folder.
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, PartialEq)]
pub struct Manifest {
    /// The folder it is in.
    pub folder: PathBuf,
    /// `None` when the file holds no JSON object.
    pub json: Option<Map<String, Value>>,
}

impl Manifest {
    pub fn read(folder: &Path) -> Option<Arc<Manifest>> {
        let bytes = std::fs::read(folder.join("package.json")).ok()?;
        let json = serde_json::from_str(&String::from_utf8_lossy(&bytes)).ok();
        Some(Arc::new(Manifest {
            folder: folder.to_path_buf(),
            json,
        }))
    }

    pub fn has(&self, field: &str) -> bool {
        self.json.as_ref().is_some_and(|json| json.contains_key(field))
    }

    /// The packages a section such as `devDependencies` names.
    pub fn names(&self, section: &str) -> impl Iterator<Item = &str> {
        self.json
            .as_ref()
            .and_then(|json| json.get(section)?.as_object())
            .into_iter()
            .flat_map(|section| section.keys().map(String::as_str))
    }
}
