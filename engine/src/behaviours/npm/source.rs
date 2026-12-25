//! What a behaviour does for a source file that no compiler looked at: the installed package, else the lockfile, else
//! the declared range.
use super::super::{Answer, range};
use super::lockfiles::{Asked, Declaring, has_lockfile, locked_versions};
use super::ranges::Spans;
use super::resolved;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Wanted<'a> {
    pub library: &'a str,
    pub versions: &'a str,
    /// The package whose dependency the library is, when the project does not use it directly.
    pub through: Option<&'a str>,
}

const SECTIONS: [&str; 4] = [
    "dependencies",
    "optionalDependencies",
    "devDependencies",
    "peerDependencies",
];

fn json(file: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

fn installed_folder(from: &Path, name: &str) -> Option<PathBuf> {
    from.ancestors()
        .map(|folder| folder.join("node_modules").join(name))
        .find(|folder| folder.join("package.json").is_file())
}

/// The version of the package Node would load, none when it is not installed. Empty when it is another package.
fn installed_version(folder: &Path, wanted: &Wanted) -> Option<Vec<String>> {
    let found = match wanted.through {
        None => installed_folder(folder, wanted.library)?,
        Some(client) => {
            let client = installed_folder(folder, client)?;
            match installed_folder(&std::fs::canonicalize(&client).unwrap_or(client), wanted.library) {
                Some(found) => found,
                None => return Some(Vec::new()),
            }
        }
    };
    let manifest = json(&found.join("package.json")).unwrap_or_default();
    let text = |key: &str| manifest.get(key).and_then(Value::as_str);
    let renamed = text("name").is_some_and(|name| name != wanted.library);
    Some(vec![
        text("version").filter(|_| !renamed).unwrap_or_default().to_string(),
    ])
}

fn declared_range(folder: &Path, library: &str) -> Option<String> {
    let manifest = json(&folder.join("package.json"))?;
    SECTIONS
        .iter()
        .find_map(|section| manifest.get(section)?.get(library)?.as_str().map(str::to_string))
}

/// The folders from this one up to the repository's.
fn repository_folders(folder: &Path) -> Vec<&Path> {
    let folders: Vec<&Path> = folder.ancestors().collect();
    let top = folders.iter().position(|current| current.join(".git").exists());
    folders[..top.map_or(folders.len(), |top| top + 1)].to_vec()
}

fn stated_versions(folder: &Path, library: &str, declared: Option<(&Path, &str)>) -> Vec<String> {
    let start = declared.map_or(folder, |(current, _)| current);
    let is_root = |current: &&Path| current.join("package.json").is_file() && has_lockfile(current);
    let Some(root) = repository_folders(start).into_iter().find(is_root) else {
        return Vec::new();
    };
    let importer = start
        .strip_prefix(root)
        .unwrap_or(start)
        .to_string_lossy()
        .replace('\\', "/");
    locked_versions(
        root,
        &Asked {
            library,
            project: declared.map(|(_, range)| Declaring {
                importer: &importer,
                range,
            }),
        },
    )
}

fn folder_of(source_file: &Path) -> PathBuf {
    let mut absolute = resolved(&std::path::absolute(source_file).unwrap_or_else(|_| source_file.to_path_buf()));
    absolute.pop();
    absolute
}

/// Whether a `package.json` between the source file and the repository's root lists one of these packages.
pub fn declares_any_of(source_file: &Path, libraries: &[String]) -> bool {
    let folder = folder_of(source_file);
    repository_folders(&folder).into_iter().any(|current| {
        libraries
            .iter()
            .any(|library| declared_range(current, library).is_some())
    })
}

pub fn answer(source_file: &Path, wanted: &Wanted) -> Answer {
    let folder = &folder_of(source_file);
    let searched = if wanted.through.is_none() {
        repository_folders(folder)
    } else {
        Vec::new()
    };
    let declaring = searched
        .into_iter()
        .find_map(|current| Some((current, declared_range(current, wanted.library)?)));
    let alias = format!("npm:{}@", wanted.library);
    if declaring
        .as_ref()
        .is_some_and(|(_, range)| range.starts_with("npm:") && !range.starts_with(&alias))
    {
        return Answer::Unknown;
    }
    let declared = declaring
        .as_ref()
        .map(|(current, range)| (*current, range.strip_prefix(&alias).unwrap_or(range)));
    let spans = declared.and_then(|(_, range)| Spans::read(range));
    let from_range = spans
        .as_ref()
        .zip(Spans::read(wanted.versions))
        .map_or(Answer::Unknown, |(declared, behaviour)| declared.answer(&behaviour));
    let used = installed_version(folder, wanted).unwrap_or_else(|| stated_versions(folder, wanted.library, declared));
    let mut answers = used.iter().map(|version| range::answer(wanted.versions, Some(version)));
    let first = answers.next().unwrap_or(from_range);
    let is_in_range = |version: &String| {
        spans
            .as_ref()
            .is_none_or(|spans| range::release(version).is_some_and(|release| spans.contains(release)))
    };
    let is_expected = first == from_range || used.iter().all(is_in_range);
    if answers.all(|answer| answer == first) && is_expected {
        first
    } else {
        Answer::Unknown
    }
}
