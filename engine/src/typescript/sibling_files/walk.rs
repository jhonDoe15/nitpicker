//! Files below folders whatever git ignores, as `projectFilesUnder` lists them with `includeIgnored`, and the code
//! files among them, as `codeFilesUnder` does.
use super::text::{Pattern, relative, utf16_order};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::Path;

const REPOSITORY_MARKER: &str = ".git";
const RUN_FILE_PREFIX: &str = ".nitpicker-diff-";
const REPORT_FOLDER: &str = "/reports/quality";
const MANIFEST: &str = "package.json";
/// Installed packages: no exclude glob matches one beside the project root, whose path from there starts with `..`.
pub const INSTALLED: &str = "node_modules";
const CODE_EXTENSIONS: &[&str] = &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// Whether the compiler reads the file as code that is no declaration.
pub fn is_code_file(file: &str) -> bool {
    CODE_EXTENSIONS.iter().any(|extension| file.ends_with(extension)) && !file.ends_with(".d.ts")
}

/// Whether a check of this run keeps the file or folder in the project for as long as its tool needs it.
pub fn is_run_file(name: &str) -> bool {
    name.starts_with(RUN_FILE_PREFIX)
}

/// Whether nitpicker writes the reports of a package to the folder.
pub fn is_package_report_folder(absolute: &str) -> bool {
    let is_owned = |owner: &str| Path::new(owner).join(MANIFEST).is_file();
    absolute.strip_suffix(REPORT_FOLDER).is_some_and(is_owned) && !Path::new(absolute).join(MANIFEST).is_file()
}

/// Lists the files below a folder. A folder with a repository of its own is left out unless it is a submodule.
pub struct Listing<'w> {
    pub submodules: &'w HashSet<String>,
    pub is_skipped: &'w dyn Fn(&str, &str) -> bool,
}

impl Listing<'_> {
    /// The files that `is_kept` takes, absolute and in UTF-16 order; none when there is no such folder.
    pub fn files(&self, root: &str, is_kept: impl Fn(&str) -> bool) -> Result<Vec<String>, String> {
        let mut found = Vec::new();
        if Path::new(root).is_dir() {
            self.walk(root, true, &is_kept, &mut found)?;
        }
        found.sort_unstable_by(|left, right| utf16_order(left, right));
        Ok(found)
    }

    fn walk(
        &self,
        directory: &str,
        is_root: bool,
        is_kept: &dyn Fn(&str) -> bool,
        files: &mut Vec<String>,
    ) -> Result<(), String> {
        let failed = |problem: std::io::Error| format!("cannot list {directory}: {problem}");
        let entries = match std::fs::read_dir(directory) {
            Err(problem) if !is_root && problem.kind() == ErrorKind::NotFound => return Ok(()),
            entries => entries.map_err(failed)?,
        };
        let first = files.len();
        let mut folders = Vec::new();
        for entry in entries {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == REPOSITORY_MARKER {
                if !is_root && !self.submodules.contains(directory) && entry.path().exists() {
                    files.truncate(first);
                    return Ok(());
                }
                continue;
            }
            if is_run_file(name) {
                continue;
            }
            let kind = entry.file_type().map_err(failed)?;
            let absolute = [directory, name].join("/");
            if kind.is_dir() && !(self.is_skipped)(&absolute, name) {
                folders.push(absolute);
            } else if kind.is_file() && is_kept(name) {
                files.push(absolute);
            }
        }
        folders
            .iter()
            .try_for_each(|folder| self.walk(folder, false, is_kept, files))
    }
}

/// The walk over the code of a project and of the packages beside it.
pub struct Walk<'a> {
    pub project_root: &'a str,
    pub excluded: Vec<Pattern>,
    pub submodules: &'a HashSet<String>,
}

impl Walk<'_> {
    fn is_skipped(&self, absolute: &str, name: &str) -> bool {
        if name.starts_with('.') || name == INSTALLED || is_package_report_folder(absolute) {
            return true;
        }
        let probe = format!("{}/x", relative(self.project_root, absolute));
        self.excluded.iter().any(|glob| glob.is_match(&probe))
    }

    /// The code files under each root in turn, each root's files in UTF-16 order.
    pub fn code_files<Root: AsRef<str>>(&self, roots: &[Root]) -> Result<Vec<String>, String> {
        let listing = Listing {
            submodules: self.submodules,
            is_skipped: &|absolute, name| self.is_skipped(absolute, name),
        };
        let files = (roots.iter()).map(|root| listing.files(root.as_ref(), is_code_file));
        Ok(files.collect::<Result<Vec<_>, _>>()?.concat())
    }
}
