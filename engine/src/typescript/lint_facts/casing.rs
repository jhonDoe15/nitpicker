//! `file-name-casing`: the casing of the file's folder, which the names of the other files there decide.
use super::project::{Project, is_true, relative};
use super::{Asked, Fact};
use crate::typescript::rules::naming::file_name_casing::{CASINGS, vote};
use crate::typescript::runner::known::Known;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, LazyLock};

const FALLBACK: &str = "kebab-case";
const LEAST_VOTES: usize = 3;

static SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:[cm]?[jt]s|[jt]sx)$").expect("pattern"));

pub type Folders = Known<Arc<HashMap<String, &'static str>>>;

/// The votes of the scripts in a folder, by name, without those the project calls generated.
fn votes_in(project: &Project, folder: &Path, shown: &str) -> HashMap<String, &'static str> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| SCRIPT.is_match(name))
        .filter_map(|name| Some((vote(&name)?, name)))
        .filter(|(_, name)| !project.layout.is_generated_path(&format!("{shown}{name}")))
        .map(|(casing, name)| (name, casing))
        .collect()
}

/// The casing most of the other files share, unless there are few of them or two casings lead.
fn majority(votes: &HashMap<String, &'static str>, own: &str) -> Option<&'static str> {
    let own = votes.get(own);
    let count = |casing: &str| {
        let all = votes.values().filter(|vote| **vote == casing).count();
        all - usize::from(own.is_some_and(|own| *own == casing))
    };
    let mut counts = CASINGS.map(|casing| (casing, count(casing)));
    counts.sort_by_key(|(_, votes)| std::cmp::Reverse(*votes));
    let [(first, most), (_, second), _] = counts;
    let voted: usize = counts.iter().map(|(_, votes)| votes).sum();
    (voted >= LEAST_VOTES && most > second).then_some(first)
}

pub fn facts(asked: &Asked) -> Result<Vec<Fact>, String> {
    let project = asked.project;
    let below = relative(&project.root, asked.file);
    let (folder, name) = asked.file.rsplit_once('/').unwrap_or(("", asked.file));
    let inside = !below.is_empty() && !below.starts_with("..");
    let shown = if inside { below.as_str() } else { name };
    let generated = project.layout.is_generated_path(shown);
    let of_folder = if is_true(asked.option("pinned")) {
        None
    } else {
        let votes = project.folders.of(folder, || {
            Arc::new(votes_in(project, Path::new(folder), &shown[..shown.len() - name.len()]))
        });
        majority(&votes, name)
    };
    let named = asked.option("casing").and_then(|casing| casing.as_str());
    Ok(vec![
        ("casing", of_folder.or(named).unwrap_or(FALLBACK).to_string()),
        ("folder", of_folder.is_some().to_string()),
        ("generated", generated.to_string()),
    ])
}
