//! The files of a project, read once: their syntax, what they import, and the Prisma schema beside them.
use crate::stated::facts::is_generated;
use crate::typescript::lines::LineTable;
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::support::each_file::is_own_code;
use crate::typescript::syntax::{self, Module};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Source {
    pub relative: String,
    pub path: PathBuf,
    pub text: String,
    pub lines: LineTable,
    /// The directives at the top of the file, such as `use client`.
    pub directives: Vec<String>,
}

pub struct Project {
    pub sources: Vec<Source>,
    pub modules: Vec<Module>,
    pub schema: String,
    index: HashMap<PathBuf, usize>,
}

fn read(root: &Path, relative: &str) -> Option<(Source, Module)> {
    let path = root.join(relative);
    let text = crate::engine::source::read_text(&path)?;
    if is_generated(&text) {
        return None;
    }
    let name = path.to_string_lossy().into_owned();
    let parsed = || {
        with_side_parsed(&name, &text, |parsed| {
            let directives = parsed
                .program
                .directives
                .iter()
                .map(|one| one.directive.to_string())
                .collect();
            (syntax::module(parsed.program), LineTable::of(parsed.text), directives)
        })
    };
    let (module, lines, directives) = crate::engine::guard::file(super::COMMAND, relative, parsed)
        .ok()
        .flatten()?;
    let relative = relative.to_string();
    Some((
        Source {
            relative,
            path,
            text,
            lines,
            directives,
        },
        module,
    ))
}

fn is_searched(folder: &str) -> bool {
    !folder.starts_with('.') && !matches!(folder, "node_modules" | "dist" | "build")
}

fn schemas(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        schema_entry(entry.path(), (&name, depth), found);
    }
}

fn schema_entry(path: PathBuf, (name, depth): (&str, usize), found: &mut Vec<PathBuf>) {
    if !path.is_dir() {
        if name.ends_with(".prisma") {
            found.push(path);
        }
    } else if depth < 6 && is_searched(name) {
        schemas(&path, depth + 1, found);
    }
}

/// Whether the rule reads this file: the project's own code, not its tests.
pub fn considered(relative: &str) -> bool {
    is_own_code(relative) && !relative.split('/').any(|folder| folder == "test" || folder == "tests")
}

impl Project {
    /// The project and the files that could not be read.
    pub fn read(root: &Path, names: &[String]) -> (Project, Vec<String>) {
        let found: Vec<_> = names.par_iter().map(|name| (name, read(root, name))).collect();
        let (mut sources, mut modules, mut lost) = (Vec::new(), Vec::new(), Vec::new());
        for (name, found) in found {
            match found {
                Some((source, module)) => {
                    sources.push(source);
                    modules.push(module);
                }
                None if crate::engine::source::read_text(&root.join(name)).is_some_and(|text| is_generated(&text)) => {}
                None => lost.push(name.clone()),
            }
        }
        let index = sources
            .iter()
            .enumerate()
            .map(|(at, source)| (source.path.clone(), at))
            .collect();
        let mut files = Vec::new();
        schemas(root, 0, &mut files);
        files.sort();
        let schema = files
            .iter()
            .filter_map(|file| crate::engine::source::read_text(file))
            .collect::<Vec<_>>();
        let project = Project {
            sources,
            modules,
            schema: schema.join("\n"),
            index,
        };
        (project, lost)
    }

    /// `@/x` or `~/x` where no config maps it: the usual mapping to the folder of the package or its `src`.
    fn aliased(&self, from: usize, specifier: &str) -> Option<usize> {
        let rest = specifier.strip_prefix("@/").or_else(|| specifier.strip_prefix("~/"))?;
        let ends = ["", ".ts", ".tsx", ".js", ".jsx", "/index.ts", "/index.tsx", "/index.js"];
        let folders = self.sources[from].path.ancestors().skip(1);
        folders
            .flat_map(|folder| [folder.join("src").join(rest), folder.join(rest)])
            .find_map(|base| {
                ends.iter().find_map(|end| {
                    let mut path = base.clone().into_os_string();
                    path.push(end);
                    self.index.get(Path::new(&path)).copied()
                })
            })
    }

    /// The file of the project an import stands for.
    pub fn imported(&self, from: usize, specifier: &str) -> Option<usize> {
        let found = Modules::shared().followed(specifier, &self.sources[from].path);
        found
            .and_then(|found| self.index.get(&found).copied())
            .or_else(|| self.aliased(from, specifier))
    }
}
