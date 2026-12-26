//! The crate model Rust rules read instead of callee text, built from files alone (no cargo, no toolchain, no
//! build): the package and workspace of a file from `Cargo.toml` (edition, dependencies with renames, features and
//! `workspace = true`, versions from `Cargo.lock`), the module tree from `mod` declarations (`#[path]` and inline
//! modules included), and the names each scope brings in with `use` and `extern crate`.
//!
//! The built-in rules ask it through `rules::crates`, which keeps one file's lookups for every rule that checks the
//! file. Other code makes a `Model` of a file and asks what a path means:
//!
//! ```ignore
//! let model = crate::rust::crates::Model::of(file);
//! if model.resolve(call).as_deref() == Some("std::thread::sleep") { .. }
//! let tokio = model.dependency("tokio").and_then(|found| found.version.as_deref());
//! ```
//!
//! A name the model cannot place resolves to `None`, and a rule treats that as "do not report", never as a guess.
//! Every `Cargo.toml` and `Cargo.lock` is read once per run, every package is built once, and module files are
//! read only when a lookup walks into them, from the parse the run holds when they are files of the run.
pub mod listed;
mod lock;
pub(in crate::rust) mod manifest;
mod modules;
mod resolve;
mod scope;
#[cfg(test)]
mod tests;

pub use lock::stated;
pub use manifest::Package;
pub use resolve::{Import, Model};
pub use scope::plain;

pub fn imports(
    file: &crate::engine::source::SourceFile,
    holder: tree_sitter::Node,
) -> std::collections::HashMap<String, Vec<String>> {
    scope::of(file, holder).imports
}
pub(in crate::rust) use resolve::{Cache, Site, bindings, folded, segments};
pub(in crate::rust) use scope::{Scope, of_items};

use std::path::{Component, Path, PathBuf};

pub fn located(file: &Path) -> bool {
    let file = normal(file);
    manifest::of(&file).is_some_and(|package| package.home_of(&file).is_some())
}

pub fn module_name(file: &Path) -> Option<String> {
    let file = normal(file);
    let package = manifest::of(&file)?;
    let within = |path: &Path| -> Vec<String> {
        let relative = path.strip_prefix(&package.directory).unwrap_or(path).with_extension("");
        relative
            .iter()
            .map(|part| part.to_string_lossy().into_owned())
            .collect()
    };
    let mut name = package.crate_name();
    let Some((root, module)) = package.home_of(&file) else {
        return Some(
            std::iter::once(name)
                .chain(within(&file))
                .collect::<Vec<_>>()
                .join("::"),
        );
    };
    if root > 0 {
        name = format!("{name}[{}]", within(&package.crates[root].root).join("/"));
    }
    Some(std::iter::once(name).chain(module).collect::<Vec<_>>().join("::"))
}

/// How many lookups deep a resolution may go before it gives up as unknown: re-exports of re-exports, globs of globs.
const DEPTH: usize = 32;

/// The absolute form of a path with `.` and `..` taken out by their text, so the same file has one key however
/// it was reached (`#[path = "../x.rs"]`, a relative run root).
pub fn normal(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut clean = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other),
        }
    }
    clean
}
