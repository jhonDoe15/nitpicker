//! The folders a project keeps its sources and tests in, `.` for the project itself.
use std::borrow::Cow;

pub const PROJECT_ROOT: &str = ".";

pub fn is_project_root(root: &str) -> bool {
    root == PROJECT_ROOT
}

pub fn to_posix(file: &str) -> Cow<'_, str> {
    if file.contains('\\') {
        Cow::Owned(file.replace('\\', "/"))
    } else {
        Cow::Borrowed(file)
    }
}

pub fn normalize_root(root: &str) -> String {
    let posix = to_posix(root);
    let segments: Vec<&str> = posix
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    if segments.is_empty() {
        PROJECT_ROOT.to_string()
    } else {
        segments.join("/")
    }
}

pub fn under_root(root: &str, rest: &str) -> String {
    if is_project_root(root) {
        rest.to_string()
    } else {
        format!("{root}/{rest}")
    }
}

/// The path below `root`, `None` for a file outside it.
pub fn below_root<'f>(file: &'f str, root: &str) -> Option<&'f str> {
    if is_project_root(root) {
        Some(file)
    } else {
        file.strip_prefix(root)?.strip_prefix('/')
    }
}

/// The start of a path under any of the roots, as the alternatives of a regular expression.
pub fn prefix_alternatives(roots: &[String]) -> String {
    let prefixes: Vec<String> = roots
        .iter()
        .map(|root| {
            if is_project_root(root) {
                String::new()
            } else {
                format!("{}/", regex::escape(root))
            }
        })
        .collect();
    prefixes.join("|")
}
