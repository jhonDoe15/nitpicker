//! The files outside a package that may import it.
use super::Workspace;
use super::places::{Places, is_below};
use crate::typescript::sibling_files::text::dirname;
use crate::typescript::sibling_files::walk::{is_package_report_folder, is_run_file};
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

pub static PAGE_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\.(?:x?html|htm|php|ejs|hbs|njk|erb|twig)$").expect("a pattern"));
static COMPONENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:vue|svelte|astro|mdx)$").expect("a pattern"));
static SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:[cm]?[jt]s|[jt]sx)$").expect("a pattern"));
static CONFIG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[tj]sconfig.*\.json|.*\.config\.[cm]?[jt]s)$").expect("a pattern"));

/// Whether a file is code the compiler reads, but no declaration file.
pub fn is_script(file: &str) -> bool {
    SCRIPT
        .find(file)
        .is_some_and(|ending| !file[..ending.start()].ends_with(".d"))
}

/// A file that may hold code between markup.
pub fn is_component(file: &str) -> bool {
    COMPONENT.is_match(file)
}

/// How another file can name the package: by its folder, or as a package.
struct Written(Vec<String>);

impl Written {
    fn is_in(&self, file: &str) -> bool {
        let bytes = std::fs::read(file).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        self.0.iter().any(|name| text.contains(name.as_str()))
    }

    /// Whether the configuration of a package names it, since an alias can hide the import.
    fn is_configured(&self, folder: &str) -> bool {
        let names = std::fs::read_dir(folder).into_iter().flatten().filter_map(Result::ok);
        names
            .filter_map(|entry| entry.file_name().into_string().ok())
            .any(|name| CONFIG.is_match(&name) && !is_run_file(&name) && self.is_in(&format!("{folder}/{name}")))
    }
}

fn beside(places: &Places, workspace: &Workspace) -> Result<Vec<String>, String> {
    let root = places.root.as_str();
    let folders: Vec<&str> = workspace.packages.iter().map(|package| package.dir.as_str()).collect();
    let (above, others): (Vec<&str>, Vec<&str>) = folders.iter().partition(|folder| is_below(root, folder));
    let Some(top) = above.iter().min_by_key(|folder| folder.len()) else {
        return Ok(Vec::new());
    };
    let own = workspace.packages.iter().filter(|package| package.dir == root);
    let folder = root.rsplit('/').next().unwrap_or(root);
    let mut names = vec![format!("{folder}/")];
    names.extend(own.map(|package| package.name.clone()).filter(|name| !name.is_empty()));
    let written = Written(names);
    let aliasing: HashSet<&str> = (others.into_iter())
        .filter(|folder| *folder != root && written.is_configured(folder))
        .collect();
    let is_importing = |file: &String| {
        let is_page = PAGE_FILE.is_match(file) || is_component(file);
        if !is_page && !is_script(file) {
            return false;
        }
        let owner = workspace.owner(dirname(file)).map(|package| package.dir.as_str());
        owner.is_some_and(|owner| aliasing.contains(owner))
            || ((is_page || owner.is_some_and(|owner| above.contains(&owner))) && written.is_in(file))
    };
    let listed = places.listed(top, &is_package_report_folder)?;
    Ok((listed.into_par_iter().map(|file| format!("{top}/{file}")))
        .filter(is_importing)
        .collect())
}

/// Those the program takes in, pages and components anywhere in the workspace, scripts of no package, and packages
/// whose own configuration names this one.
pub fn outside(places: &Places, workspace: &Workspace, program: &[String]) -> Result<Vec<String>, String> {
    let mut known = HashSet::new();
    let found = program.iter().cloned().chain(beside(places, workspace)?);
    Ok(found
        .filter(|file| !is_below(file, &places.root) && known.insert(file.clone()))
        .collect())
}
