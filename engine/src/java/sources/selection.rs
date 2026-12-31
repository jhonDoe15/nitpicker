use super::generated::Generated;
use super::lexical;
use crate::project::glob::Globs;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const BUILD_OUTPUTS: [&str; 3] = ["build", "target", ".gradle"];
const BUILD_FILES: [&str; 3] = ["build.gradle", "build.gradle.kts", "pom.xml"];

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Module {
    qualifier: Option<String>,
    source_roots: Vec<String>,
    kotlin_source_roots: Vec<String>,
    test_source_roots: Vec<String>,
    kotlin_test_source_roots: Vec<String>,
    kotlin_excluded_files: Vec<String>,
    published: bool,
}

impl Module {
    /// The folder of the module as a package, and whether it is published.
    pub fn package(&self) -> (String, bool) {
        (self.qualifier.clone().unwrap_or_default(), self.published)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub root: String,
    #[serde(default)]
    pub kotlin: bool,
    pub projects: Vec<Module>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub analyze_generated: bool,
}

/// `path.posix.normalize` of a relative path.
fn normalized(root: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for segment in root.split('/') {
        match segment {
            "" | "." => {}
            ".." if kept.last().is_some_and(|last| *last != "..") => {
                kept.pop();
            }
            other => kept.push(other),
        }
    }
    if kept.is_empty() {
        return ".".to_string();
    }
    let slash = if root.ends_with('/') { "/" } else { "" };
    let lead = if root.starts_with('/') { "/" } else { "" };
    format!("{lead}{}{slash}", kept.join("/"))
}

/// The roots that lie inside the project and outside its build outputs.
fn roots(java: &[String], kotlin: &[String], with_kotlin: bool) -> Vec<String> {
    let kotlin = if with_kotlin { kotlin } else { &[] };
    let outside =
        |root: &str| root == ".." || root.starts_with("../") || root.split('/').any(|segment| segment == "build");
    let mut roots: Vec<String> = Vec::new();
    for root in java.iter().chain(kotlin).map(|root| normalized(root)) {
        if !outside(&root) && !roots.contains(&root) {
            roots.push(root);
        }
    }
    roots
}

fn path_inside(project: &Path, relative: &str) -> Result<PathBuf, String> {
    let full = lexical(&project.join(relative));
    full.starts_with(project)
        .then_some(full)
        .ok_or_else(|| format!("{relative} is outside {}", project.display()))
}

/// The folders below `root` whose files belong elsewhere: its build outputs and the roots of the other kind.
fn apart(project: &Path, folder: &Path, root: &str, others: &[String]) -> Vec<PathBuf> {
    let whole = matches!(root, "" | ".");
    let is_module = whole || BUILD_FILES.iter().any(|name| folder.join(name).exists());
    let mut apart: Vec<PathBuf> = BUILD_OUTPUTS
        .iter()
        .filter(|_| is_module)
        .map(|output| folder.join(output))
        .collect();
    let others = others.iter().map(|other| lexical(&project.join(other)));
    apart.extend(others.filter(|other| other != folder && other.starts_with(folder)));
    apart
}

struct Listing {
    root: PathBuf,
    /// The files of the whole project, in the order JavaScript sorts them.
    all: Vec<String>,
}

impl Listing {
    /// The files below `folder`, relative to the project. A folder of a repository of its own is listed by itself.
    fn below(&self, folder: &Path) -> Result<Vec<String>, String> {
        let prefix: String = folder
            .strip_prefix(&self.root)
            .unwrap_or(folder)
            .components()
            .map(|segment| format!("{}/", segment.as_os_str().to_string_lossy()))
            .collect();
        let nested = folder
            .ancestors()
            .take_while(|above| **above != self.root)
            .any(|above| above.join(".git").exists());
        if nested {
            let own = crate::listing::files(folder, &[])?;
            return Ok(own.into_iter().map(|file| format!("{prefix}{file}")).collect());
        }
        let start = self
            .all
            .partition_point(|file| crate::project::by_code_units(file, &prefix) == std::cmp::Ordering::Less);
        let inside = self.all[start..].iter().take_while(|file| file.starts_with(&prefix));
        Ok(inside.cloned().collect())
    }
}

/// The selected files, relative to the project root, with the qualifier of the module each belongs to.
pub fn select(request: &Request) -> Result<Vec<(String, String)>, String> {
    let project_root = lexical(Path::new(&request.root));
    let listing = Listing {
        all: crate::listing::files(&project_root, &[])?,
        root: project_root.clone(),
    };
    let excluded = Globs::new(&request.exclude)?;
    let mut found: Vec<(String, &str)> = Vec::new();
    for project in &request.projects {
        let qualifier = project.qualifier.as_deref().unwrap_or("");
        let own = roots(&project.source_roots, &project.kotlin_source_roots, request.kotlin);
        let tests = roots(
            &project.test_source_roots,
            &project.kotlin_test_source_roots,
            request.kotlin,
        );
        for root in &own {
            let folder = path_inside(&project_root, root)?;
            let apart = apart(&project_root, &folder, root, &tests);
            let files = listing.below(&folder)?.into_iter().filter(|file| {
                (file.ends_with(".java") || request.kotlin && file.ends_with(".kt"))
                    && !apart.iter().any(|inner| project_root.join(file).starts_with(inner))
                    && !project.kotlin_excluded_files.contains(file)
            });
            found.extend(files.map(|file| (file, qualifier)));
        }
    }
    let generated = Generated::of(&project_root)?;
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut selected: Vec<(String, String)> = Vec::new();
    for (file, qualifier) in found.into_iter().rev() {
        if excluded.is_match(&file) {
            continue;
        }
        match at.get(&file) {
            Some(known) => selected[*known].1 = qualifier.to_string(),
            None => {
                at.insert(file.clone(), selected.len());
                selected.push((file, qualifier.to_string()));
            }
        }
    }
    let mut kept = Vec::with_capacity(selected.len());
    for (file, qualifier) in selected {
        if request.analyze_generated || !generated.holds(&file)? {
            kept.push((file, qualifier));
        }
    }
    Ok(kept)
}
