//! The version of an installed npm package, found next to the declaration file the compiler resolved.
use std::path::{Component, Path, PathBuf};

const NODE_MODULES: &str = "/node_modules/";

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
    version_in(&folder)
}

fn version_in(folder: &Path) -> Option<String> {
    let text = std::fs::read_to_string(folder.join("package.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    manifest.get("version").and_then(|version| version.as_str()).map(str::to_string)
}

/// The version of the package that `file` gets: the nearest `node_modules/<name>` above it.
pub fn installed_version(file: &Path, name: &str) -> Option<String> {
    let mut folders = file.ancestors().skip(1).map(|folder| folder.join("node_modules").join(name));
    version_in(&folders.find(|folder| folder.join("package.json").is_file())?)
}
