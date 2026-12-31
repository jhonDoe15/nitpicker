//! Which files of a project the rules over all its modules read, and the package each one belongs to.
use crate::typescript::runner::Project;
use crate::typescript::runner::layout::roots::{below_root, is_project_root};
use rayon::prelude::*;

const NON_PRODUCTION_FOLDERS: [&str; 4] = ["__mocks__", "__fixtures__", "fixtures", "stories"];
const STORY_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// Whether a part of the path is a folder of mocks, fixtures or stories.
pub fn is_non_production(path: &str) -> bool {
    path.split('/').any(|part| NON_PRODUCTION_FOLDERS.contains(&part))
}

fn is_story(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').is_some_and(|(stem, extension)| {
        STORY_EXTENSIONS.contains(&extension) && (stem.ends_with(".stories") || stem.ends_with(".story"))
    })
}

pub fn is_production(file: &str) -> bool {
    !is_non_production(file) && !is_story(file)
}

/// The longest source root around the file, empty for the project's own or for none.
fn source_root<'r>(roots: &'r [String], file: &str) -> &'r str {
    let named = roots
        .iter()
        .filter(|root| !is_project_root(root) && below_root(file, root).is_some());
    named.max_by_key(|root| root.len()).map_or("", String::as_str)
}

/// The nearest folder with a `package.json`, else the source root.
fn package_of(project: &Project, file: &str) -> String {
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let folder = if folder.is_empty() {
        project.root.clone()
    } else {
        project.root.join(folder)
    };
    let nearest = project.manifests(&folder).next();
    let inside = nearest.and_then(|manifest| Some(manifest.folder.strip_prefix(&project.root).ok()?.to_owned()));
    match inside {
        Some(folder) => folder.to_string_lossy().replace('\\', "/"),
        None => source_root(&project.layout.source_roots, file).to_string(),
    }
}

/// The production files under the source roots, each with its package.
pub fn production(project: &Project) -> Vec<(&str, String)> {
    let files = project.code_files(&project.layout.source_roots);
    (files.into_par_iter())
        .filter(|file| project.layout.is_source_file(file) && is_production(file))
        .map(|file| (file, package_of(project, file)))
        .collect()
}
