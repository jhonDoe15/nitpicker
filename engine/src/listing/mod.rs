//! The files of a project as `shared/project-files` lists them: inside a repository, what git tracks and what it does
//! not ignore, with the files of registered submodules and without nested repositories; elsewhere, what a walk of the
//! folders finds. Symbolic links and the files of running checks are left out.
pub mod command;
mod repository;
#[cfg(test)]
mod tests;
mod walk;

use std::path::{Path, PathBuf};

const REPOSITORY_MARKER: &str = ".git";
const RUN_FILE_PREFIX: &str = ".nitpicker-diff-";

fn has_marker(folder: &Path) -> bool {
    folder.join(REPOSITORY_MARKER).exists()
}

fn is_run_file(relative: &str) -> bool {
    relative.split('/').any(|segment| segment.starts_with(RUN_FILE_PREFIX))
}

/// The paths below `directory`, relative to it with `/`, in the order JavaScript sorts texts. A file below a folder
/// whose name is in `skipped` is left out, as is everything when `directory` is no folder.
pub fn files(directory: &Path, skipped: &[&str]) -> Result<Vec<String>, String> {
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let directory: PathBuf = std::path::absolute(directory)
        .map_err(|problem| format!("cannot resolve {}: {problem}", directory.display()))?
        .components()
        .collect();
    let top = directory.ancestors().find(|folder| has_marker(folder));
    let listed = match top {
        Some(top) => repository::files(top, &directory)?,
        None => None,
    };
    let mut files = match listed {
        Some(listed) => listed,
        None => walk::files(&directory)?,
    };
    files.retain(|file| {
        let folders = file.rsplit_once('/').map_or("", |(folders, _)| folders);
        !folders.split('/').any(|folder| skipped.contains(&folder))
    });
    files.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    Ok(files)
}
