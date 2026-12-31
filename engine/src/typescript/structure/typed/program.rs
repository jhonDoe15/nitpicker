//! The files the typed checks read as one program: those of the project's config, its own config files and scripts,
//! and what other packages of the workspace import from it.
use super::Given;
use super::config::{Config, Paths};
use super::workspace::places::{Places, extension, is_below};
use super::workspace::{Workspace, entries::Sources};
use crate::typescript::runner::layout::roots::to_posix;
use crate::typescript::sibling_files::reach::{Package, Resolution, relevant_files};
use crate::typescript::sibling_files::scans::scans_of;
use crate::typescript::sibling_files::text::{relative, resolve};
use crate::typescript::sibling_files::walk::{is_code_file, is_run_file};
use std::collections::HashSet;

const SCRIPTS: &str = "scripts";

pub struct Program {
    pub config: Config,
    pub root_names: Vec<String>,
}

/// The project's own `*.config.*` files beside its manifest, in the order the folder lists them.
pub(super) fn root_configs(root: &str) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(root).map_err(|problem| format!("cannot list {root}: {problem}"))?;
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            let stem = name
                .strip_suffix(extension(name))
                .and_then(|stem| stem.strip_suffix('.'));
            is_code_file(name) && !is_run_file(name) && stem.is_some_and(|stem| stem.ends_with(".config"))
        })
        .collect();
    names.sort_unstable();
    Ok(names.iter().map(|name| format!("{root}/{name}")).collect())
}

fn siblings(places: &Places, workspace: &Workspace, config: &Config, given: &Given) -> Result<Vec<String>, String> {
    let root = &places.root;
    let folders: Vec<&str> = (workspace.packages.iter().map(|package| package.dir.as_str()))
        .filter(|folder| folder != root && !is_below(root, folder))
        .collect();
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let files = places.code_below(&folders)?;
    let scans = scans_of(&files, given.scans.as_deref())?;
    let known = |package: &super::workspace::Package| Package {
        dir: package.dir.clone(),
        name: package.name.clone(),
    };
    let packages: Vec<Package> = workspace.packages.iter().map(known).collect();
    let base_url = config.base_url().map(|base| resolve("/", base));
    let resolution = Resolution {
        project_root: root,
        packages: &packages,
        aliases: &config.aliases(root),
        base_url: base_url.as_deref(),
    };
    Ok(relevant_files(&resolution, &files, &scans))
}

impl Program {
    pub fn of(places: &Places, workspace: &Workspace, sources: &Sources, given: &Given) -> Result<Program, String> {
        let root = &places.root;
        let layout = &places.project().layout;
        let named: Paths = sources.paths(&workspace.packages);
        let config = Config::read(&given.config, given.config_help.as_deref(), root, named)?;
        let mut own = root_configs(root)?;
        own.extend(places.below(&format!("{root}/{SCRIPTS}"))?);
        own.retain(|file| is_code_file(file) && !layout.is_excluded(&to_posix(&relative(root, file))));
        let siblings = siblings(places, workspace, &config, given)?;
        let mut known = HashSet::new();
        let mut root_names = [config.files.clone(), own, siblings].concat();
        root_names.retain(|file| known.insert(file.clone()));
        Ok(Program { config, root_names })
    }
}
