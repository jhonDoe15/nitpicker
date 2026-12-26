//! The sibling walk: every code file under each sibling package, as `codeFilesUnder` lists them with the walk of
//! `projectFilesUnderEach` that includes ignored files.
use super::text::{glob_matches, relative, utf16_order};
use std::path::Path;

const REPOSITORY_MARKER: &str = ".git";
const REPORT_FOLDER: &str = "/reports/quality";
const MANIFEST: &str = "package.json";
const CODE_EXTENSIONS: &[&str] = &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

pub struct Walk<'a> {
    pub project_root: &'a str,
    pub excluded_globs: &'a [String],
}

pub fn is_code_file(file: &str) -> bool {
    CODE_EXTENSIONS.iter().any(|extension| file.ends_with(extension)) && !file.ends_with(".d.ts")
}

fn is_package_report_folder(absolute: &str) -> bool {
    let is_owned = |owner: &str| Path::new(owner).join(MANIFEST).is_file();
    absolute.strip_suffix(REPORT_FOLDER).is_some_and(is_owned) && !Path::new(absolute).join(MANIFEST).is_file()
}

impl Walk<'_> {
    fn is_skipped(&self, absolute: &str, name: &str) -> bool {
        if name.starts_with('.') || is_package_report_folder(absolute) {
            return true;
        }
        let probe = format!("{}/x", relative(self.project_root, absolute));
        self.excluded_globs.iter().any(|glob| glob_matches(glob, &probe))
    }

    /// The code files under each root in turn, each root's files in UTF-16 order of their relative path; an error
    /// when the walk meets something only Node can decide (a nested repository, a name that is not UTF-8).
    pub fn code_files(&self, roots: &[String]) -> Result<Vec<String>, String> {
        let mut found = Vec::new();
        for root in roots {
            if !Path::new(root).is_dir() {
                continue;
            }
            let first = found.len();
            self.walk(root, root, &mut found)?;
            found[first..].sort_unstable_by(|left: &String, right| utf16_order(left, right));
        }
        Ok(found)
    }

    fn walk(&self, root: &str, directory: &str, files: &mut Vec<String>) -> Result<(), String> {
        let entries = std::fs::read_dir(directory).map_err(|problem| format!("cannot list {directory}: {problem}"))?;
        for entry in entries {
            let entry = entry.map_err(|problem| format!("cannot list {directory}: {problem}"))?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or_else(|| format!("a name in {directory} is not UTF-8"))?;
            if name == REPOSITORY_MARKER {
                if directory != root && entry.path().exists() {
                    return Err(format!("{directory} holds a repository"));
                }
                continue;
            }
            let kind = entry
                .file_type()
                .map_err(|problem| format!("cannot read {directory}/{name}: {problem}"))?;
            if kind.is_dir() {
                let absolute = [directory, name].join("/");
                if !self.is_skipped(&absolute, name) {
                    self.walk(root, &absolute, files)?;
                }
            } else if kind.is_file() && is_code_file(name) {
                files.push([directory, name].join("/"));
            }
        }
        Ok(())
    }
}
