//! The workspace's `package.json` as knip's dependency checks read it: the lists `addWorkspace` keeps, and where
//! `PackagePeeker` finds a dependency in the text.
use super::issues::{Kind, Place};
use crate::typescript::knip::enable::truthy;
use crate::typescript::knip::follow::handle::DEPENDENCY_LISTS;
use crate::typescript::knip::unused_files::{Hand, hand};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct Manifest {
    pub json: Value,
    text: String,
}

impl Manifest {
    pub(super) fn read(dir: &Path) -> Result<Manifest, Hand> {
        let Ok(text) = crate::engine::encoding::read_typescript(dir.join("package.json")) else {
            return hand("package.json unreadable");
        };
        let Some(json) = serde_json::from_str::<Value>(&text).ok().filter(Value::is_object) else {
            return hand("package.json unreadable");
        };
        let manifest = Manifest { json, text };
        let is_map = |field: &str| {
            manifest
                .json
                .get(field)
                .is_none_or(|value| value.is_null() || value.is_object())
        };
        if let Some(field) = DEPENDENCY_LISTS
            .iter()
            .chain(&["peerDependenciesMeta", "engines"])
            .find(|field| !is_map(field))
        {
            return hand(format!("{field} of the manifest is not an object"));
        }
        if manifest.json.get("name").is_some_and(|name| !name.is_string()) {
            return hand("a name of the manifest that is not text");
        }
        if manifest.json.get("workspaces").is_some() || dir.join("pnpm-workspace.yaml").exists() {
            return hand("a workspace with workspaces");
        }
        Ok(manifest)
    }

    fn map(&self, field: &str) -> Option<&Map<String, Value>> {
        self.json.get(field).and_then(Value::as_object)
    }

    pub(super) fn names(&self, field: &str) -> Vec<String> {
        self.map(field)
            .into_iter()
            .flat_map(|names| names.keys().cloned())
            .collect()
    }

    pub(super) fn has(&self, field: &str, name: &str) -> bool {
        self.map(field).is_some_and(|names| names.contains_key(name))
    }

    pub(super) fn lists(&self, name: &str) -> bool {
        DEPENDENCY_LISTS.iter().any(|field| self.has(field, name))
    }

    /// `pkgName` of the workspace.
    pub(super) fn name(&self) -> Option<&str> {
        self.json.get("name").and_then(Value::as_str)
    }

    pub(super) fn has_engine(&self, name: &str) -> bool {
        truthy(self.map("engines").and_then(|engines| engines.get(name)))
    }

    pub(super) fn optional_peers(&self) -> BTreeSet<String> {
        let meta = self.map("peerDependenciesMeta");
        let optional = |name: &String| {
            truthy(
                meta.and_then(|meta| meta.get(name))
                    .and_then(|meta| meta.get("optional")),
            )
        };
        self.names("peerDependencies").into_iter().filter(optional).collect()
    }

    /// Whether `build` reads the package's published types: it is not private and publishes its own folder.
    pub(super) fn is_published(&self) -> bool {
        let directory = self
            .json
            .get("publishConfig")
            .and_then(|config| config.get("directory"));
        !truthy(self.json.get("private")) && !truthy(directory)
    }

    /// `PackagePeeker.getLocation`: the first line below the last mention of the section that has the quoted name,
    /// whichever section that line is in.
    pub(super) fn place(&self, kind: Kind, name: &str) -> Option<Place> {
        let section = format!("\"{}\"", kind.name());
        let lines: Vec<&str> = self.text.split('\n').collect();
        let start = lines
            .iter()
            .rposition(|line| section_of(line) == Some(section.as_str()))?;
        let quoted = format!("\"{name}\"");
        let units = |text: &str| text.encode_utf16().count();
        let index = (start + 1..lines.len()).find(|&index| lines[index].contains(&quoted))?;
        let column = units(&lines[index][..lines[index].find(name)?]);
        let before: usize = lines[..index].iter().map(|line| units(line) + 1).sum();
        Some(Place {
            pos: before + column,
            line: index + 1,
            col: column + 1,
        })
    }
}

fn section_of(line: &str) -> Option<&'static str> {
    [
        "\"dependencies\"",
        "\"devDependencies\"",
        "\"optionalPeerDependencies\"",
    ]
    .into_iter()
    .find(|section| line.contains(section))
}
