//! What the batch suggestions read from the project's files: the version of an installed package, found next to
//! the declaration file the compiler resolved, and version comparisons.
use regex::Regex;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

const NODE_MODULES: &str = "/node_modules/";
const TYPEORM_MINOR: u64 = 3;
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\.(\d+)").expect("pattern"));

/// `path.resolve` of an absolute path: `.` and `..` folded, no trailing separator.
fn resolved(path: &Path) -> PathBuf {
    let mut found = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                found.pop();
            }
            Component::CurDir => {}
            other => found.push(other),
        }
    }
    found
}

/// `packageVersion`: the `version` of `node_modules/<name>/package.json` in the `node_modules` folder that holds
/// the declaration file.
pub fn package_version(declaration_file: &str, name: &str) -> Option<String> {
    let normalized = declaration_file.replace('\\', "/");
    let index = normalized.rfind(NODE_MODULES)?;
    let base = resolved(Path::new(&normalized[..index + NODE_MODULES.len()]));
    let folder = resolved(&base.join(name));
    if !folder.starts_with(&base) || folder == base {
        return None;
    }
    let text = std::fs::read_to_string(folder.join("package.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    manifest.get("version").and_then(|version| version.as_str()).map(str::to_string)
}

/// `isAtLeast`: the version's major and minor number are at least these.
pub fn is_at_least(version: Option<&str>, major: u64, minor: u64) -> bool {
    let Some(found) = VERSION.captures(version.unwrap_or_default()) else { return false };
    let number = |at: usize| found.get(at).and_then(|part| part.as_str().parse::<u64>().ok());
    let (Some(found_major), Some(found_minor)) = (number(1), number(2)) else { return false };
    found_major > major || (found_major == major && found_minor >= minor)
}

/// `isModernTypeorm`: TypeORM 0.3 or later.
pub fn is_modern_typeorm(version: Option<&str>) -> bool {
    is_at_least(version, 0, TYPEORM_MINOR)
}

const DEPENDENCY_SECTIONS: [&str; 4] = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"];

enum Manifest {
    Unreadable,
    Found(PathBuf, Vec<String>),
}

fn manifest_at(directory: &Path) -> Option<Manifest> {
    let file = directory.join("package.json");
    let text = std::fs::read_to_string(&file).ok()?;
    let Ok(serde_json::Value::Object(value)) = serde_json::from_str::<serde_json::Value>(&text) else { return Some(Manifest::Unreadable) };
    if !DEPENDENCY_SECTIONS.iter().any(|section| value.contains_key(*section)) {
        return None;
    }
    let names = DEPENDENCY_SECTIONS.iter().filter_map(|section| value.get(*section).and_then(|entries| entries.as_object())).flat_map(|entries| entries.keys().cloned()).collect();
    Some(Manifest::Found(file, names))
}

fn nearest_manifest(directory: &Path) -> Option<Manifest> {
    directory.ancestors().find_map(manifest_at)
}

/// `projectDependencies`: the names every `package.json` from the file's folder up lists as dependencies.
pub fn project_dependencies(file: &str) -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    let absolute = std::path::absolute(file).unwrap_or_else(|_| PathBuf::from(file));
    let mut pending = absolute.parent().map(Path::to_path_buf);
    while let Some(directory) = pending.take() {
        let Some(Manifest::Found(manifest, found)) = nearest_manifest(&directory) else { break };
        names.extend(found);
        let folder = manifest.parent().map(Path::to_path_buf).unwrap_or_default();
        pending = folder.parent().map(Path::to_path_buf);
    }
    names
}
