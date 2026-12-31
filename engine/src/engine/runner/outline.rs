//! The outlines the project pass reads: the part of each file that other files can see.
use super::{parse_in, parse_text};
use crate::engine::source::{AttributesAbove, SourceFile};
use crate::engine::{Language, Options, guard};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A file's outline for the project pass, or `None` when it cannot be read, parsed or walked. The caller reads the
/// file itself, so that one it holds parsed is not parsed again.
pub fn outline_from(
    path: &Path,
    read: impl FnOnce() -> Option<SourceFile>,
    language: &dyn Language,
) -> Option<SourceFile> {
    outlined(path, || {
        project_outline(read().filter(|file| guard::within_limit(&file.tree))?, language)
    })
}

/// A file's outline with the file it was made from, for a caller that keeps the parsed file.
pub fn outline_and_file(
    path: &PathBuf,
    language: &dyn Language,
    options: &Options,
) -> Option<(SourceFile, SourceFile)> {
    outlined(path, || {
        let file = walkable(path, language, options)?;
        let outline = match language.outline(&file) {
            Some(text) => outline_file(file.path.clone(), text, language)?,
            None => file.clone(),
        };
        Some((outline, file))
    })
}

fn walkable(path: &PathBuf, language: &dyn Language, options: &Options) -> Option<SourceFile> {
    parse_in(path, language, options.encoding).filter(|file| guard::within_limit(&file.tree))
}

fn outlined<T>(path: &Path, work: impl FnOnce() -> Option<T>) -> Option<T> {
    guard::file("outline", &path.to_string_lossy(), work).ok().flatten()
}

pub(crate) fn project_outline(file: SourceFile, language: &dyn Language) -> Option<SourceFile> {
    match language.outline(&file) {
        Some(text) => outline_file(file.path, text, language),
        None => Some(file),
    }
}

fn outline_file(path: String, text: String, language: &dyn Language) -> Option<SourceFile> {
    let tree = parse_text(&text, language)?;
    let names = language.names(&text, &tree);
    Some(SourceFile {
        path,
        text,
        tree,
        names,
        lone_returns: Vec::new(),
        above: AttributesAbove::default(),
        patterns: OnceLock::default(),
    })
}
