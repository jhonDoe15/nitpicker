//! What the limits read of each file.
use super::classes::links::Names;
use super::classes::measures::{Measure, measures};
use super::refused;
use super::stories::components::{Component, components};
use crate::pass::Opened;
use crate::typescript::runner::Project;
use crate::typescript::structure::shape::Shape;
use crate::typescript::structure::{SourceAnalysis, analyzed};
use crate::typescript::tree::Tree;
use crate::typescript::{ParsedFile, SharedFile, with_parsed};
use std::collections::HashMap;

const PASS: &str = "structure";

pub struct Facts {
    pub analysis: SourceAnalysis,
    pub classes: Vec<Measure>,
    pub names: Names,
    pub components: Vec<Component>,
}

/// The facts of each file, or why it has none.
pub type Read<'p> = HashMap<&'p str, Result<Facts, String>>;

/// What `read` gives of the parsed file at `path`, an error when it has no tree.
fn found<Found>(path: &str, parsed: &ParsedFile, read: impl FnOnce() -> Found) -> Result<Found, String> {
    if !parsed.has_tree {
        return Err(refused::reason(path, parsed.written).unwrap_or_else(|| parsed.errors.join("; ")));
    }
    Ok(read())
}

/// What `find` reads of a file, the inner error when the file has no tree.
pub fn of_file<Found>(
    project: &Project,
    file: &str,
    find: impl FnOnce(&Shape) -> Found,
) -> Result<Result<Found, String>, String> {
    let text = project.text(file)?;
    let path = project.root.join(file);
    let path = path.to_string_lossy();
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let read = |parsed: &ParsedFile| {
        found(&path, parsed, || {
            let tree = &Tree::of(parsed.program);
            find(&Shape { file: parsed, tree })
        })
    };
    let find = || with_parsed(&path, text, read);
    Ok(crate::engine::guard::file(PASS, file, find).and_then(|found| found))
}

fn facts(shape: &Shape, file: &str) -> Facts {
    Facts {
        analysis: analyzed(shape, file),
        classes: measures(shape),
        names: Names::of(shape.file),
        components: components(shape),
    }
}

/// What the limits read of a file of the pass, the inner error when it has no tree.
pub fn read(project: &Project, file: &str, opened: &Opened) -> Result<Result<Facts, String>, String> {
    let text = project.text(file)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let find = |parsed: &SharedFile| {
        let shape = || Shape {
            file: parsed,
            tree: parsed.tree(),
        };
        found(opened.path(), parsed, || facts(&shape(), file))
    };
    Ok(crate::engine::guard::file(PASS, file, || opened.script(text, find)).and_then(|found| found))
}
