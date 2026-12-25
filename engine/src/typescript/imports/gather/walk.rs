//! The directory walk of `gather-initial-sources`, one directory at a time.
use crate::typescript::js_regex::JsRegex;
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::Path;

pub struct Filters<'a> {
    pub skip: Vec<JsRegex>,
    pub include_only: Option<JsRegex>,
    pub extensions: HashSet<&'a str>,
}

const COMPOUND_EXTENSIONS: [&str; 4] = [".d.ts", ".d.cts", ".d.mts", ".coffee.md"];

/// Walks `directory`, whose entries' paths are `prefix` followed by their names, and appends the files it keeps.
pub fn directory(directory: &Path, prefix: &str, filters: &Filters, files: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", directory.display()))?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{}: a name that is not UTF-8", directory.display()))?;
        let label = format!("{prefix}{name}");
        let units: Vec<u16> = label.encode_utf16().collect();
        if any_match(&filters.skip, &units)? {
            continue;
        }
        let path = directory.join(name);
        let metadata = match std::fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        if metadata.is_dir() {
            self::directory(&path, &format!("{label}/"), filters, files)?;
        } else if filters.extensions.contains(extension(&label)) && included(filters, &units)? {
            files.push(label);
        }
    }
    Ok(())
}

fn tested(regex: &JsRegex, units: &[u16]) -> Result<bool, String> {
    regex
        .test(units)
        .ok_or_else(|| format!("matching {} ran too long", String::from_utf16_lossy(units)))
}

fn any_match(patterns: &[JsRegex], units: &[u16]) -> Result<bool, String> {
    for regex in patterns {
        if tested(regex, units)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn included(filters: &Filters, units: &[u16]) -> Result<bool, String> {
    filters
        .include_only
        .as_ref()
        .map_or(Ok(true), |regex| tested(regex, units))
}

/// dependency-cruiser's `getExtension`: the declaration and literate CoffeeScript endings, else Node's `extname`.
pub fn extension(path: &str) -> &str {
    if let Some(ending) = COMPOUND_EXTENSIONS.iter().find(|ending| path.ends_with(*ending)) {
        return &path[path.len() - ending.len()..];
    }
    node_extname(path)
}

/// `path.posix.extname`, step for step.
fn node_extname(path: &str) -> &str {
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
