//! The files of a folder that no repository holds.
use super::{REPOSITORY_MARKER, has_marker, is_run_file};
use std::fs::{DirEntry, FileType};
use std::io::ErrorKind;
use std::path::Path;

fn entries(folder: &Path) -> Result<Vec<(DirEntry, FileType, String)>, String> {
    let problem = |error: std::io::Error| format!("cannot list {}: {error}", folder.display());
    let listed = match std::fs::read_dir(folder) {
        Ok(listed) => listed,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => return Ok(Vec::new()),
        Err(error) => return Err(problem(error)),
    };
    listed
        .map(|entry| {
            let entry = entry.map_err(problem)?;
            let kind = entry.file_type().map_err(problem)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            Ok((entry, kind, name))
        })
        .collect()
}

/// Whether the folder has a repository of its own, told from its entries.
fn holds_repository(folder: &Path, listed: &[(DirEntry, FileType, String)]) -> bool {
    let marker = listed.iter().find(|(_, _, name)| name == REPOSITORY_MARKER);
    marker.is_some_and(|(_, kind, _)| !kind.is_symlink() || has_marker(folder))
}

pub fn files(directory: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    let mut pending = vec![(String::new(), entries(directory)?)];
    while let Some((prefix, listed)) = pending.pop() {
        for (entry, kind, name) in listed {
            if name == REPOSITORY_MARKER || is_run_file(&name) {
                continue;
            }
            if kind.is_file() {
                files.push(format!("{prefix}{name}"));
            } else if kind.is_dir() {
                let folder = entry.path();
                let below = entries(&folder)?;
                if !holds_repository(&folder, &below) {
                    pending.push((format!("{prefix}{name}/"), below));
                }
            }
        }
    }
    Ok(files)
}
