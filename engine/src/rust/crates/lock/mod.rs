use super::manifest::{self, MANIFEST, PACKAGE, table};
use super::normal;
use std::collections::HashMap;
use std::path::Path;
use toml::Value;

const LOCK: &str = "Cargo.lock";
const REGISTRIES: &[&str] = &["registry+", "sparse+"];

pub struct Stated {
    pub requirements: Vec<Option<String>>,
    pub locked: Vec<String>,
    pub elsewhere: bool,
}

pub fn stated(file: &Path, library: &str) -> Option<Stated> {
    let package = manifest::of(file)?;
    let named: Vec<_> = package
        .dependencies
        .values()
        .filter(|dependency| dependency.package == library)
        .collect();
    let root = normal(package.workspace.as_deref().unwrap_or(&package.directory));
    let lock = table(&root.join(LOCK));
    let entries = lock
        .as_ref()
        .and_then(|lock| lock.get(PACKAGE))
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let entries: Vec<&Value> = entries
        .filter(|entry| entry.get("name").and_then(Value::as_str) == Some(library))
        .collect();
    let foreign = |entry: &&Value| {
        let source = entry.get("source").and_then(Value::as_str);
        source.is_some_and(|source| !REGISTRIES.iter().any(|start| source.starts_with(start)))
    };
    let elsewhere =
        named.iter().any(|dependency| dependency.elsewhere) || entries.iter().any(foreign) || patched(&root, library);
    let requirements = named.iter().map(|dependency| dependency.requirement.clone()).collect();
    let locked = entries
        .iter()
        .filter_map(|entry| entry.get("version").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    Some(Stated {
        requirements,
        locked,
        elsewhere,
    })
}

fn patched(root: &Path, library: &str) -> bool {
    let Some(manifest) = table(&root.join(MANIFEST)) else {
        return false;
    };
    let patches = manifest
        .get("patch")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(|sources| sources.values());
    patches
        .filter_map(Value::as_table)
        .flatten()
        .any(|(name, patch)| patch.get(PACKAGE).and_then(Value::as_str).unwrap_or(name) == library)
}

pub struct Lock(HashMap<String, Vec<String>>);

impl Lock {
    pub fn of(root: &Path) -> Lock {
        let mut versions: HashMap<String, Vec<String>> = HashMap::new();
        let read = table(&root.join(LOCK));
        let entries = read
            .as_ref()
            .and_then(|lock| lock.get(PACKAGE))
            .and_then(Value::as_array);
        for entry in entries.into_iter().flatten() {
            let field = |key: &str| entry.get(key).and_then(Value::as_str);
            if let (Some(name), Some(version)) = (field("name"), field("version")) {
                versions.entry(name.to_string()).or_default().push(version.to_string());
            }
        }
        Lock(versions)
    }

    pub fn version(&self, package: &str, requirement: Option<&str>) -> Option<String> {
        let versions = self.0.get(package)?;
        if let [only] = versions.as_slice() {
            return Some(only.clone());
        }
        let wanted = compatible(requirement?)?;
        let mut accepted = versions
            .iter()
            .filter(|version| version.starts_with(&wanted) || **version == wanted[..wanted.len() - 1]);
        match (accepted.next(), accepted.next()) {
            (Some(version), None) => Some(version.clone()),
            _ => None,
        }
    }
}

fn compatible(requirement: &str) -> Option<String> {
    let bare = requirement.trim().trim_start_matches(['^', '=', '~', ' ']);
    let mut kept = Vec::new();
    for part in bare.split('.') {
        if part.is_empty() || !part.chars().all(|letter| letter.is_ascii_digit()) {
            break;
        }
        kept.push(part);
        if part != "0" {
            break;
        }
    }
    (!kept.is_empty()).then(|| format!("{}.", kept.join(".")))
}
