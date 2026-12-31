use super::run::{self, Failure};
use serde::Serialize;
use std::borrow::Cow;
use std::path::Path;

pub const RENAME_LIMIT_SETTING: &str = "diff.renameLimit=20000";
pub const RENAME_DETECTION: &str = "--find-renames=50%";

#[derive(Debug, Default, Serialize)]
pub struct Changes {
    pub renames: Vec<(String, String)>,
    pub added: Vec<String>,
    pub deleted: Vec<String>,
    pub touched: Vec<String>,
}

pub fn read(root: &Path, merge_base: &str, head: &str) -> Result<Changes, Failure> {
    let range = format!("{merge_base}...{head}");
    let args = [
        "-c",
        RENAME_LIMIT_SETTING,
        "diff",
        RENAME_DETECTION,
        "--name-status",
        "-z",
        &range,
    ];
    parse(&run::text(root, &args)?)
}

fn parse(output: &str) -> Result<Changes, Failure> {
    let mut changes = Changes::default();
    let mut seen: [std::collections::HashSet<String>; 3] = Default::default();
    let mut fields = output.split('\0').filter(|field| !field.is_empty());
    while let Some(status) = fields.next() {
        let count = if status.starts_with('R') { 2 } else { 1 };
        let paths: Vec<String> = fields
            .by_ref()
            .take(count)
            .map(|path| normalized(path).into_owned())
            .collect();
        if paths.len() != count {
            return Err(Failure {
                message: "Malformed git rename output: missing changed path".to_string(),
            });
        }
        let [added, deleted, touched] = &mut seen;
        for path in &paths {
            record(&mut changes.touched, touched, path);
        }
        match (status.chars().next(), paths.as_slice()) {
            (Some('R'), [from, to]) => changes.renames.push((from.clone(), to.clone())),
            (Some('A'), [path]) => record(&mut changes.added, added, path),
            (Some('D'), [path]) => record(&mut changes.deleted, deleted, path),
            _ => {}
        }
    }
    Ok(changes)
}

fn record(list: &mut Vec<String>, seen: &mut std::collections::HashSet<String>, path: &str) {
    if seen.insert(path.to_string()) {
        list.push(path.to_string());
    }
}

pub fn normalized(path: &str) -> Cow<'_, str> {
    let plain = !path.is_empty()
        && !path.contains('\\')
        && !path.contains("//")
        && !path.split('/').any(|part| part == "." || part == "..");
    if plain {
        return Cow::Borrowed(path);
    }
    let slashed = path.replace('\\', "/");
    let absolute = slashed.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in slashed.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            _ => parts.push(part),
        }
    }
    let mut joined = format!("{}{}", if absolute { "/" } else { "" }, parts.join("/"));
    if joined.is_empty() {
        joined.push('.');
    } else if slashed.ends_with('/') && !parts.is_empty() {
        joined.push('/');
    }
    Cow::Owned(joined)
}
