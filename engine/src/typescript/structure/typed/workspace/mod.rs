//! The packages of the workspace a project is in: its own, the workspace's root and those the root's globs name.
pub mod entries;
pub mod importers;
pub mod places;
pub mod pnpm;

use crate::project::glob::Globs;
use crate::typescript::resolve::{Json, json_object};
use crate::typescript::sibling_files::text::{dirname, relative};
use crate::typescript::sibling_files::walk::is_package_report_folder;
use places::{Places, is_below, joined};
use std::collections::HashSet;
use std::path::Path;

const MANIFEST: &str = "package.json";
const PNPM_WORKSPACE: &str = "pnpm-workspace.yaml";
const REPOSITORY: &str = ".git";
const MAX_DEPTH: usize = 4;
const PUBLISH_FIELDS: [&str; 5] = ["main", "exports", "bin", "files", "publishConfig"];

pub struct Package {
    pub dir: String,
    pub name: String,
    pub manifest: Json,
    pub published: bool,
}

pub struct Workspace {
    /// The project's own package first, then the root's, then the members.
    pub packages: Vec<Package>,
    longest_first: Vec<usize>,
}

fn manifest_in(folder: &str) -> Json {
    let bytes = std::fs::read(format!("{folder}/{MANIFEST}")).unwrap_or_default();
    json_object(&String::from_utf8_lossy(&bytes)).unwrap_or(Json::Object(Vec::new()))
}

fn texts(value: Option<&Json>) -> Vec<String> {
    match value {
        Some(Json::List(items)) => items.iter().filter_map(Json::text).map(String::from).collect(),
        _ => Vec::new(),
    }
}

/// The globs that say which folders below this one are packages, those with a `!` in front leave folders out.
fn patterns(folder: &str) -> Vec<String> {
    let manifest = manifest_in(folder);
    let declared = match manifest.get("workspaces") {
        Some(list @ Json::List(_)) => texts(Some(list)),
        Some(named) => texts(named.get("packages")),
        None => Vec::new(),
    };
    let pnpm = std::fs::read(format!("{folder}/{PNPM_WORKSPACE}"))
        .map(|bytes| pnpm::packages(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default();
    let clean = |pattern: String| {
        let (left_out, glob) = match pattern.strip_prefix('!') {
            Some(glob) => ("!", glob),
            None => ("", pattern.as_str()),
        };
        let glob = glob.strip_prefix("./").unwrap_or(glob);
        format!("{left_out}{}", glob.strip_suffix('/').unwrap_or(glob))
    };
    declared.into_iter().chain(pnpm).map(clean).collect()
}

/// The folder and those above it, up to the root of its repository.
fn up_to_repository(folder: &str) -> Vec<&str> {
    let mut found = vec![folder];
    let mut current = folder;
    while current != "/" && !Path::new(current).join(REPOSITORY).exists() && dirname(current) != current {
        current = dirname(current);
        found.push(current);
    }
    found
}

fn members(places: &Places, root: &str) -> Result<Vec<String>, String> {
    let patterns = patterns(root);
    let (left_out, included): (Vec<&str>, Vec<&str>) =
        (patterns.iter().map(String::as_str)).partition(|pattern| pattern.starts_with('!'));
    let included = Globs::new(&included)?;
    let left_out = Globs::new(&left_out.iter().map(|pattern| &pattern[1..]).collect::<Vec<_>>())?;
    let excluded = places::excluded(places.project())?;
    let is_skipped = |absolute: &str| {
        let below = relative(root, absolute);
        let name = below.rsplit('/').next().unwrap_or(&below);
        name.starts_with('.')
            || excluded.iter().any(|glob| glob.is_match(&format!("{below}/x")))
            || is_package_report_folder(absolute)
    };
    let mut known = HashSet::new();
    let listed = places.listed(root, &is_skipped)?;
    let folders = (listed.iter()).filter_map(|file| match file.rsplit_once('/') {
        Some((folder, MANIFEST)) => Some(folder),
        _ => None,
    });
    Ok(folders
        .filter(|folder| known.insert(*folder))
        .filter(|folder| folder.split('/').count() <= MAX_DEPTH)
        .filter(|folder| included.is_match(folder) && !left_out.is_match(folder))
        .map(|folder| joined(root, folder))
        .collect())
}

fn package(dir: String) -> Option<Package> {
    let manifest = manifest_in(&dir);
    let name = manifest.get("name")?.text()?.to_string();
    let is_private = manifest.get("private") == Some(&Json::Bool(true));
    Some(Package {
        dir,
        name,
        published: !is_private && PUBLISH_FIELDS.iter().any(|field| manifest.get(field).is_some()),
        manifest,
    })
}

impl Workspace {
    pub fn of(places: &Places) -> Result<Workspace, String> {
        let root = (up_to_repository(&places.root).into_iter()).find(|folder| !patterns(folder).is_empty());
        let mut folders = vec![places.root.clone()];
        if let Some(root) = root {
            folders.push(root.to_string());
            folders.extend(members(places, root)?);
        }
        let mut known = HashSet::new();
        folders.retain(|folder| known.insert(folder.clone()));
        let packages: Vec<Package> = folders.into_iter().filter_map(package).collect();
        let mut longest_first: Vec<usize> = (0..packages.len()).collect();
        longest_first.sort_by_key(|at| std::cmp::Reverse(packages[*at].dir.encode_utf16().count()));
        Ok(Workspace {
            packages,
            longest_first,
        })
    }

    /// The package a file belongs to: the one with the longest path above it.
    pub fn owner(&self, file: &str) -> Option<&Package> {
        (self.longest_first.iter().map(|at| &self.packages[*at]))
            .find(|package| file == package.dir || is_below(file, &package.dir))
    }
}
