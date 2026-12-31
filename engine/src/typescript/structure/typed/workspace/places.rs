//! Where the files of a project and of the repository around it are, as absolute paths with `/`.
use crate::project::glob::Globs;
use crate::typescript::resolve::normalized;
use crate::typescript::runner::Project;
use crate::typescript::sibling_files::text::{Pattern, relative};
use crate::typescript::sibling_files::walk::{INSTALLED, Listing, Walk, is_package_report_folder};
use serde::Deserialize;
use std::collections::HashSet;

/// The repository a project is in, as nitpicker lists it.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Repository {
    /// Its folder, when that is another one than the project's.
    root: Option<String>,
    /// Its files, relative to that folder.
    #[serde(default)]
    files: Vec<String>,
    /// The folders of its submodules.
    #[serde(default)]
    submodules: HashSet<String>,
}

pub struct Places<'p> {
    pub root: String,
    project: &'p Project,
    repository: Repository,
}

/// `path.join`: `below` under `folder` with its `.` and `..` resolved.
pub fn joined(folder: &str, below: &str) -> String {
    if below.is_empty() {
        return folder.to_string();
    }
    normalized(&format!("{folder}/{below}"))
}

pub fn is_below(file: &str, folder: &str) -> bool {
    file.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

pub fn extension(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[dot + 1..],
        _ => "",
    }
}

/// The files outside the folders that `is_skipped` names, by the absolute path of each folder.
fn outside<'f>(root: &str, files: &'f [String], is_skipped: &dyn Fn(&str) -> bool) -> Vec<&'f str> {
    let mut known = std::collections::HashMap::new();
    let mut is_left_out = |file: &str| {
        let mut skipped = false;
        for (at, _) in file.match_indices('/') {
            let folder = &file[..at];
            skipped = skipped
                || *known
                    .entry(folder.to_string())
                    .or_insert_with(|| is_skipped(&format!("{root}/{folder}")));
        }
        skipped
    };
    (files.iter().map(String::as_str))
        .filter(|file| !is_left_out(file))
        .collect()
}

impl<'p> Places<'p> {
    pub fn new(project: &'p Project, repository: Repository) -> Result<Places<'p>, String> {
        let root = project
            .root
            .to_str()
            .ok_or("the path of the project is not Unicode")?
            .replace('\\', "/");
        Ok(Places {
            root,
            project,
            repository,
        })
    }

    pub fn project(&self) -> &'p Project {
        self.project
    }

    /// The files nitpicker lists below a folder that holds the project, relative to it, without the folders that
    /// `is_skipped` names. Outside a repository every file below it counts.
    pub fn listed(&self, folder: &str, is_skipped: &dyn Fn(&str) -> bool) -> Result<Vec<String>, String> {
        let owned = |files: Vec<&str>| files.into_iter().map(String::from).collect();
        if folder == self.root {
            return Ok(owned(outside(folder, &self.project.files, is_skipped)));
        }
        let Some(top) = &self.repository.root else {
            let listing = Listing {
                submodules: &self.repository.submodules,
                is_skipped: &|absolute, name| name == INSTALLED || is_skipped(absolute),
            };
            let files = listing.files(folder, |_| true)?;
            return Ok((files.iter())
                .map(|file| file[folder.len() + 1..].to_string())
                .collect());
        };
        let below = relative(top, folder);
        let files: Vec<String> = (self.repository.files.iter())
            .filter_map(|file| {
                if below.is_empty() {
                    return Some(file.clone());
                }
                Some(file.strip_prefix(&below)?.strip_prefix('/')?.to_string())
            })
            .collect();
        Ok(owned(outside(folder, &files, is_skipped)))
    }

    /// The project's listed files outside the folders nitpicker writes its reports to.
    pub fn files(&self) -> Vec<&'p str> {
        outside(&self.root, &self.project.files, &is_package_report_folder)
    }

    /// Every code file below the folders, whatever git ignores, but for what the project's layout excludes.
    pub fn code_below<Root: AsRef<str>>(&self, folders: &[Root]) -> Result<Vec<String>, String> {
        let walk = Walk {
            project_root: &self.root,
            excluded: excluded(self.project)?,
            submodules: &self.repository.submodules,
        };
        walk.code_files(folders)
    }

    /// Every file below a folder, whatever git ignores.
    pub fn below(&self, folder: &str) -> Result<Vec<String>, String> {
        let listing = Listing {
            submodules: &self.repository.submodules,
            is_skipped: &|_, _| false,
        };
        listing.files(folder, |_| true)
    }
}

pub fn excluded(project: &Project) -> Result<Vec<Pattern>, String> {
    (project.layout.globs.excluded.iter())
        .map(|glob| Pattern::new(glob))
        .collect()
}

/// The files that one of the globs takes. A glob without any syntax names its file.
pub fn matching<'f>(
    files: &[&'f str],
    globs: &[String],
    placed: impl Fn(&str) -> String,
) -> Result<Vec<&'f str>, String> {
    let (written, named): (Vec<&String>, Vec<&String>) =
        globs.iter().partition(|glob| glob.contains(['*', '?', '{', '\\']));
    let named: HashSet<&str> = named.into_iter().map(String::as_str).collect();
    let written = Globs::new(&written)?;
    let takes = |file: &&&str| {
        let file = placed(file);
        named.contains(file.as_str()) || written.is_match(&file)
    };
    Ok(files.iter().filter(takes).copied().collect())
}
