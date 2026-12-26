//! What the batch suggestions read from the project's files: the names it depends on, and version comparisons.
use crate::typescript::rules::dependencies::manifest::nearest_manifest;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const TYPEORM_MINOR: u64 = 3;
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\.(\d+)").expect("pattern"));

/// `isAtLeast`: the version's major and minor number are at least these.
pub fn is_at_least(version: Option<&str>, major: u64, minor: u64) -> bool {
    let Some(found) = VERSION.captures(version.unwrap_or_default()) else {
        return false;
    };
    let number = |at: usize| found.get(at).and_then(|part| part.as_str().parse::<u64>().ok());
    let (Some(found_major), Some(found_minor)) = (number(1), number(2)) else {
        return false;
    };
    found_major > major || (found_major == major && found_minor >= minor)
}

/// `isModernTypeorm`: TypeORM 0.3 or later.
pub fn is_modern_typeorm(version: Option<&str>) -> bool {
    is_at_least(version, 0, TYPEORM_MINOR)
}

/// `projectDependencies`: the names every `package.json` from the file's folder up lists as dependencies.
pub fn project_dependencies(file: &str) -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    let absolute = std::path::absolute(file).unwrap_or_else(|_| PathBuf::from(file));
    let mut pending = absolute.parent().map(Path::to_path_buf);
    while let Some(directory) = pending.take() {
        let Some(manifest) = nearest_manifest(&directory) else {
            break;
        };
        names.extend(manifest.dependencies().map(|(name, _)| name.clone()));
        pending = manifest.folder.parent().map(Path::to_path_buf);
    }
    names
}
