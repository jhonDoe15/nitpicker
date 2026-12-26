//! `importingDependency` (`package-facts.mts`): the default import of a package the project already depends on, where
//! the file can load it.
use crate::typescript::rules::Context;
use crate::typescript::rules::dependencies::manifest::{Manifest, manifest_of};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::imports::Importer;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static BOUNDED_RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\^~]?(\d+)(?:\.(?:\d+|x)){0,2}$").expect("pattern"));

pub struct Dependency {
    pub module: &'static str,
    pub local: &'static str,
    /// The first major version that only an ECMAScript module can load.
    pub esm_only_from: u64,
}

fn is_module_file(path: &str, manifest: &Manifest) -> bool {
    let named = |endings: [&str; 2]| endings.iter().any(|ending| path.ends_with(ending));
    !named([".cjs", ".cts"]) && (named([".mjs", ".mts"]) || manifest.is_module())
}

fn is_usable(path: &str, dependency: &Dependency) -> bool {
    let Some(manifest) = manifest_of(path) else {
        return false;
    };
    let Some(version) = manifest.runtime_version(dependency.module) else {
        return false;
    };
    let major = || {
        let found = BOUNDED_RANGE.captures(version.as_str()?.trim())?;
        found.get(1)?.as_str().parse::<u64>().ok()
    };
    is_module_file(path, &manifest) || major().is_some_and(|major| major < dependency.esm_only_from)
}

/// The name the package has in the file, and the edit that imports it.
pub fn importing_dependency(context: &Context, call: Node, dependency: &Dependency) -> Option<(String, Vec<Edit>)> {
    if !is_usable(context.file.path, dependency) {
        return None;
    }
    let (local, import) = Importer::of(context)?.default(&[dependency.module], dependency.local, &[call])?;
    Some((local, import.edits()))
}
