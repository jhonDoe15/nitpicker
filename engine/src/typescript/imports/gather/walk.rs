//! The directory walk of `gather-initial-sources`, one directory at a time.
use crate::typescript::import_graph::config::patterns::Pattern;
use std::collections::HashSet;
use std::fs::DirEntry;
use std::io::ErrorKind;
use std::path::Path;

pub struct Filters<'a> {
    /// The patterns of entries not to walk into or keep.
    pub skip: Vec<&'a Pattern>,
    /// The pattern that the files to keep match.
    pub include_only: Option<&'a Pattern>,
    pub extensions: HashSet<&'a str>,
}

const COMPOUND_EXTENSIONS: [&str; 4] = [".d.ts", ".d.cts", ".d.mts", ".coffee.md"];

fn is_skipped(filters: &Filters, label: &str) -> Result<bool, String> {
    for pattern in &filters.skip {
        if pattern.test(label)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the entry is a folder, a link followed; `None` for a link that leads nowhere.
fn is_folder(entry: &DirEntry) -> Result<Option<bool>, String> {
    let problem = |error: std::io::Error| format!("{}: {error}", entry.path().display());
    let kind = entry.file_type().map_err(problem)?;
    if !kind.is_symlink() {
        return Ok(Some(kind.is_dir()));
    }
    match std::fs::metadata(entry.path()) {
        Ok(target) => Ok(Some(target.is_dir())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(problem(error)),
    }
}

/// Walks `directory`, whose entries' paths are `prefix` followed by their names, and appends the files it keeps.
pub fn directory(directory: &Path, prefix: &str, filters: &Filters, files: &mut Vec<String>) -> Result<(), String> {
    let problem = |error: std::io::Error| format!("{}: {error}", directory.display());
    for entry in std::fs::read_dir(directory).map_err(problem)? {
        let entry = entry.map_err(problem)?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{}: a name that is not UTF-8", directory.display()))?;
        let label = format!("{prefix}{name}");
        if is_skipped(filters, &label)? {
            continue;
        }
        match is_folder(&entry)? {
            Some(true) => self::directory(&entry.path(), &format!("{label}/"), filters, files)?,
            Some(false) if filters.extensions.contains(extension(&label)) => {
                if filters.include_only.map_or(Ok(true), |only| only.test(&label))? {
                    files.push(label);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// dependency-cruiser's `getExtension`: the declaration and literate CoffeeScript endings, else Node's `extname`.
pub fn extension(path: &str) -> &str {
    if let Some(ending) = COMPOUND_EXTENSIONS.iter().find(|ending| path.ends_with(*ending)) {
        return &path[path.len() - ending.len()..];
    }
    node_extname(path)
}

/// `path.posix.extname`, step for step.
pub fn node_extname(path: &str) -> &str {
    let bytes = path.as_bytes();
    let (mut start_dot, mut start_part, mut end) = (None, 0, None);
    let mut matched_slash = true;
    let mut pre_dot_state = 0;
    for index in (0..bytes.len()).rev() {
        let code = bytes[index];
        if code == b'/' {
            if !matched_slash {
                start_part = index + 1;
                break;
            }
            continue;
        }
        if end.is_none() {
            matched_slash = false;
            end = Some(index + 1);
        }
        if code == b'.' {
            if start_dot.is_none() {
                start_dot = Some(index);
            } else if pre_dot_state != 1 {
                pre_dot_state = 1;
            }
        } else if start_dot.is_some() {
            pre_dot_state = -1;
        }
    }
    match (start_dot, end) {
        (Some(dot), Some(end))
            if pre_dot_state != 0 && !(pre_dot_state == 1 && dot + 1 == end && dot == start_part + 1) =>
        {
            &path[dot..end]
        }
        _ => "",
    }
}
