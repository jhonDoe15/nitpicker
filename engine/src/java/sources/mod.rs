//! The Java and Kotlin sources of a project's build modules, as `projectSourceFiles` of
//! `adapters/review-rules/java-sources.mts` picks them, without the generated ones.
pub mod command;
mod configs;
mod generated;
mod selection;
#[cfg(test)]
mod tests;

use std::path::{Component, Path, PathBuf};

pub use selection::{Module, Request, select};

/// `path.resolve` of JavaScript for an absolute path: `.` and `..` taken out by their text alone.
fn lexical(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            other => resolved.push(other),
        }
    }
    resolved
}
