//! What the limits read of each file.
use super::classes::links::Names;
use super::classes::measures::{Measure, measures};
use super::stories::components::{Component, components};
use crate::typescript::runner::Project;
use crate::typescript::structure::shape::Shape;
use crate::typescript::structure::{SourceAnalysis, analyzed};
use crate::typescript::tree::Tree;
use crate::typescript::{ParsedFile, with_parsed};
use rayon::prelude::*;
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

/// What `find` reads of a file, the inner error when the file has no tree.
pub fn of_file<Found>(
    project: &Project,
    file: &str,
    find: impl FnOnce(&Shape) -> Found,
) -> Result<Result<Found, String>, String> {
    let text = project.text(file)?;
    let path = project.root.join(file);
    let read = |parsed: &ParsedFile| {
        if !parsed.has_tree {
            return Err(parsed.errors.join("; "));
        }
        let tree = Tree::of(parsed.program);
        Ok(find(&Shape {
            file: parsed,
            tree: &tree,
        }))
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let find = || with_parsed(&path.to_string_lossy(), text, read);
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

/// Reads the files. One that cannot be opened ends the run.
pub fn read<'p>(project: &'p Project, files: Vec<&'p str>) -> Result<Read<'p>, String> {
    files
        .into_par_iter()
        .map(|file| Ok((file, of_file(project, file, |shape| facts(shape, file))?)))
        .collect()
}
