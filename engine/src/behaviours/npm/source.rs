//! What a behaviour does for a source file that no compiler looked at: the installed package, else the lockfile, else
//! the declared range.
use super::super::{Answer, range};
use super::lockfiles::{Asked, has_lockfile, locked_versions};
use super::ranges::Spans;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Wanted<'a> {
    pub library: &'a str,
    pub versions: &'a str,
    /// The package whose dependency the library is, when the project does not use it directly.
    pub through: Option<&'a str>,
}

const SECTIONS: [&str; 4] = ["dependencies", "optionalDependencies", "devDependencies", "peerDependencies"];

fn json(file: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

fn installed_folder(from: &Path, name: &str) -> Option<PathBuf> {
    from.ancestors().map(|folder| folder.join("node_modules").join(name)).find(|folder| folder.join("package.json").is_file())
}

/// The answer for the package Node would load, none when it is not installed.
fn installed_answer(folder: &Path, wanted: &Wanted) -> Option<Answer> {
    let found = match wanted.through {
        None => installed_folder(folder, wanted.library)?,
        Some(client) => {
            let client = installed_folder(folder, client)?;
            let real = std::fs::canonicalize(&client).unwrap_or(client);
            match installed_folder(&real, wanted.library) {
                Some(found) => found,
                None => return Some(Answer::Unknown),
            }
        }
    };
    let Some(manifest) = json(&found.join("package.json")) else { return Some(Answer::Unknown) };
    let text = |key: &str| manifest.get(key).and_then(Value::as_str);
    let renamed = text("name").is_some_and(|name| name != wanted.library);
    Some(range::answer(wanted.versions, text("version").filter(|_| !renamed)))
}

fn declared_range(folder: &Path, library: &str) -> Option<String> {
    let manifest = json(&folder.join("package.json"))?;
    SECTIONS.iter().find_map(|section| manifest.get(section)?.get(library)?.as_str().map(str::to_string))
}

fn agreed(versions: &[String], range: &str) -> Answer {
    let mut answers = versions.iter().map(|version| range::answer(range, Some(version)));
    let first = answers.next().unwrap_or(Answer::Unknown);
    if answers.all(|answer| answer == first) { first } else { Answer::Unknown }
}

/// The answer of the files that say what would be installed, looked for no further up than the repository.
fn stated_answer(folder: &Path, wanted: &Wanted) -> Answer {
    let mut searched: Vec<&Path> = Vec::new();
    for current in folder.ancestors() {
        searched.push(current);
        if current.join(".git").exists() {
            break;
        }
    }
    let direct = searched.iter().filter(|_| wanted.through.is_none());
    let declaring = direct.copied().find_map(|current| declared_range(current, wanted.library).map(|range| (current, range)));
    let declared = match declaring.as_ref().map(|(_, range)| range.as_str()) {
        Some(range) => match range.strip_prefix("npm:") {
            Some(alias) => match alias.strip_prefix(wanted.library).and_then(|rest| rest.strip_prefix('@')) {
                Some(range) => Some(range),
                None => return Answer::Unknown,
            },
            None => Some(range),
        },
        None => None,
    };
    let start = declaring.as_ref().map_or(folder, |(current, _)| current);
    let lock_root = searched.into_iter().find(|current| start.starts_with(current) && current.join("package.json").is_file() && has_lockfile(current));
    let locked = lock_root.map(|root| {
        let importer = start.strip_prefix(root).unwrap_or(start).to_string_lossy().replace('\\', "/");
        locked_versions(root, &Asked { library: wanted.library, importer: declared.map(|_| importer.as_str()), declared })
    });
    let locked = locked.unwrap_or_default();
    let spans = declared.and_then(Spans::read);
    let from_range = spans.as_ref().zip(Spans::read(wanted.versions)).map_or(Answer::Unknown, |(declared, behaviour)| declared.answer(&behaviour));
    if locked.is_empty() {
        return from_range;
    }
    let from_lock = agreed(&locked, wanted.versions);
    let fits = |version: &String| spans.as_ref().is_none_or(|spans| range::release(version).is_some_and(|release| spans.contains(release)));
    if from_lock == from_range || locked.iter().any(fits) { from_lock } else { Answer::Unknown }
}

pub fn answer(source_file: &Path, wanted: &Wanted) -> Answer {
    let absolute = std::path::absolute(source_file).unwrap_or_else(|_| source_file.to_path_buf());
    let Some(folder) = absolute.parent() else { return Answer::Unknown };
    installed_answer(folder, wanted).unwrap_or_else(|| stated_answer(folder, wanted))
}
