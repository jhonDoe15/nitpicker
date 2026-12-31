//! Items the author keeps although nothing uses them: `allow(dead_code)` on the file, on a module around it, or in
//! the `[lints]` of the package or its workspace.
use super::items::is_plain;
use crate::rust::crates::Package;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use toml::Table;

/// Lints whose `allow` keeps an unused item.
pub const LINTS: &[&str] = &["dead_code", "unused"];
const INNER: &[&str] = &["#![allow(", "#![expect("];

/// Whether the text of a file allows dead code in all of it.
pub fn in_text(text: &str) -> bool {
    let starts = text
        .lines()
        .any(|line| INNER.iter().any(|start| line.trim_start().starts_with(start)));
    starts
        && INNER.iter().flat_map(|start| text.split(start).skip(1)).any(|rest| {
            let lints = rest.split_once(")]").map_or("", |(lints, _)| lints);
            lints.split(',').any(|lint| LINTS.contains(&lint.trim()))
        })
}

/// Whether a module around the one at `place` of the library allows dead code or hands its modules to a macro.
pub fn around(package: &Package, place: &[String]) -> bool {
    let Some(library) = package.crates.first() else {
        return false;
    };
    (0..place.len()).any(|depth| {
        let Some(outer) = library.module(&place[..depth]) else {
            return false;
        };
        let text = std::fs::read_to_string(&outer.file).unwrap_or_default();
        in_text(&text) || !is_declared_plainly(&text, &place[depth])
    })
}

fn is_declared_plainly(text: &str, module: &str) -> bool {
    let declaration = format!("mod {module};");
    text.match_indices(&declaration).all(|(at, _)| {
        let before = &text[..at];
        let own = &before[before.rfind([';', '}']).map_or(0, |end| end + 1)..];
        own.split("#[")
            .skip(1)
            .filter_map(|rest| rest.rsplit_once(']'))
            .all(|(attribute, _)| is_plain(attribute))
    })
}

fn table_of(folder: &Path) -> Option<Table> {
    std::fs::read_to_string(folder.join("Cargo.toml")).ok()?.parse().ok()
}

/// What the manifests of each package say, read once for all of its files.
#[derive(Default)]
pub struct Manifests(Mutex<HashMap<PathBuf, bool>>);

impl Manifests {
    pub fn allow_dead_code(&self, package: &Package) -> bool {
        let known = self.0.lock().expect("lock").get(&package.directory).copied();
        known.unwrap_or_else(|| {
            let found = in_manifest(package);
            self.0.lock().expect("lock").insert(package.directory.clone(), found);
            found
        })
    }
}

/// Whether the manifest sets a lint that finds dead code to `allow`.
fn in_manifest(package: &Package) -> bool {
    let own = table_of(&package.directory).unwrap_or_default();
    let Some(lints) = own.get("lints") else { return false };
    let shared = package
        .workspace
        .as_deref()
        .filter(|_| lints.get("workspace").is_some())
        .and_then(table_of);
    let lints = shared
        .as_ref()
        .map_or(Some(lints), |root| root.get("workspace")?.get("lints"));
    let Some(rustc) = lints.and_then(|lints| lints.get("rust")) else {
        return false;
    };
    LINTS
        .iter()
        .filter_map(|lint| rustc.get(lint))
        .any(|level| level.as_str().or_else(|| level.get("level")?.as_str()) == Some("allow"))
}
