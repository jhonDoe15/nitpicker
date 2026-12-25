//! The names that the code of an installed package uses, its own code and that of the packages it depends on.
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const MODULES: &str = "/node_modules/";
/// How many packages and how many bytes are read for one parent before it counts as one that may read every prop.
const PACKAGES: usize = 80;
const BYTES: u64 = 40_000_000;
/// Packages that hand children on without reading their props.
const PLAIN: [&str; 2] = ["react", "react-dom"];

/// The folder of the installed package that a file is part of.
pub fn package_of(path: &str) -> Option<&str> {
    let start = path.rfind(MODULES)? + MODULES.len();
    let mut parts = path[start..].split('/');
    let first = parts.next()?;
    let length = if first.starts_with('@') { first.len() + 1 + parts.next()?.len() } else { first.len() };
    Some(&path[..start + length])
}

/// The package with the code for a package of types: `@types/a__b` is for `@a/b`.
fn code_folder(folder: &str) -> Option<PathBuf> {
    let Some((modules, name)) = folder.rsplit_once("/@types/") else { return Some(PathBuf::from(folder)) };
    let name = name.split_once("__").map_or(name.to_string(), |(scope, name)| format!("@{scope}/{name}"));
    installed(Path::new(modules), &name)
}

/// The folder that code in `from` loads the package `name` from.
fn installed(from: &Path, name: &str) -> Option<PathBuf> {
    from.ancestors()
        .map(
            |folder| {
                if folder.ends_with("node_modules") {
                    folder.join(name)
                } else {
                    folder.join("node_modules").join(name)
                }
            },
        )
        .find(|folder| folder.join("package.json").is_file())
        .and_then(|folder| fs::canonicalize(folder).ok())
}

fn dependencies(folder: &Path) -> Option<Vec<String>> {
    let written = fs::read_to_string(folder.join("package.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&written).ok()?;
    let named =
        |key: &str| manifest[key].as_object().into_iter().flat_map(|found| found.keys().cloned()).collect::<Vec<_>>();
    Some([named("dependencies"), named("peerDependencies")].concat())
}

fn is_code(path: &Path) -> bool {
    path.extension().is_some_and(|found| ["js", "cjs", "mjs", "jsx"].iter().any(|known| found == *known))
}

fn add_names(code: &str, names: &mut HashSet<String>) {
    let is_part = |found: char| found.is_alphanumeric() || found == '_' || found == '$' || found == '-';
    for name in code.split(|found| !is_part(found)).filter(|name| !name.is_empty()) {
        if !names.contains(name) {
            names.insert(name.to_string());
        }
    }
}

/// Adds the names in the code of one package and tells whether it has code; none when it has too much.
fn read_package(folder: &Path, bytes: &mut u64, names: &mut HashSet<String>) -> Option<bool> {
    let mut pending = vec![folder.to_path_buf()];
    let mut has_code = false;
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).ok()?.flatten() {
            let (path, kind) = (entry.path(), entry.file_type().ok()?);
            if kind.is_dir() && !path.ends_with("node_modules") {
                pending.push(path);
            } else if kind.is_file() && is_code(&path) {
                *bytes += entry.metadata().ok()?.len();
                if *bytes > BYTES {
                    return None;
                }
                add_names(&String::from_utf8_lossy(&fs::read(&path).ok()?), names);
                has_code = true;
            }
        }
    }
    Some(has_code)
}

fn names_of(folder: &str) -> Option<HashSet<String>> {
    let first = fs::canonicalize(code_folder(folder)?).ok()?;
    let (mut names, mut bytes) = (HashSet::new(), 0);
    let mut seen = HashSet::from([first.clone()]);
    let mut pending = vec![first];
    while let Some(folder) = pending.pop() {
        if seen.len() > PACKAGES {
            return None;
        }
        let has_code = read_package(&folder, &mut bytes, &mut names)?;
        if !has_code && seen.len() == 1 {
            return None;
        }
        for name in dependencies(&folder)?.iter().filter(|name| !PLAIN.contains(&name.as_str())) {
            if let Some(found) = installed(&folder, name).filter(|found| !seen.contains(found)) {
                seen.insert(found.clone());
                pending.push(found);
            }
        }
    }
    Some(names)
}

#[derive(Default)]
pub struct Packages {
    names: HashMap<String, Option<HashSet<String>>>,
}

impl Packages {
    /// Whether the code of the package in `folder`, or of one it depends on, names the prop anywhere.
    pub fn may_name(&mut self, folder: &str, prop: &str) -> bool {
        let names = self.names.entry(folder.to_string()).or_insert_with(|| names_of(folder));
        names.as_ref().is_none_or(|names| names.contains(prop))
    }
}
