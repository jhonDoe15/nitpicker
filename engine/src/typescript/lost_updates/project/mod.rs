//! The source files of a project, parsed once and kept, with what its settings say about the database.
pub mod databases;

use crate::stated::facts::{is_generated, is_test};
use crate::typescript::lines::LineTable;
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::syntax::{self as ir, Module};
use databases::Settings;
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static COMPARES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\.set\(\s*['"]optimisticConcurrency['"]\s*,\s*true"#).expect("valid"));

pub struct Source {
    pub relative: String,
    pub path: PathBuf,
    pub text: String,
    pub lines: LineTable,
    /// Runs while requests run: no test, seed, migration or script.
    pub serves: bool,
}

pub struct Project {
    pub sources: Vec<Source>,
    pub modules: Vec<Module>,
    pub settings: Settings,
    index: HashMap<PathBuf, usize>,
}

fn serves(relative: &str) -> bool {
    let (folders, name) = relative.rsplit_once('/').unwrap_or(("", relative));
    let offline = |folder: &str| matches!(folder, "scripts" | "migrations" | "seeds" | "seeders" | "seed");
    !is_test(relative)
        && !folders.split('/').any(offline)
        && ![".", "-", "_"].iter().any(|end| {
            name.strip_prefix("seed")
                .or_else(|| name.strip_prefix("fix"))
                .is_some_and(|rest| rest.starts_with(end))
        })
}

fn read(root: &Path, relative: &str) -> Option<(Source, Module)> {
    let path = root.join(relative);
    let text = crate::engine::source::read_text(&path)?;
    let name = path.to_string_lossy().into_owned();
    let parsed = || {
        with_side_parsed(&name, &text, |parsed| {
            (ir::module(parsed.program), LineTable::of(parsed.text))
        })
    };
    let (module, lines) = crate::engine::guard::file(super::COMMAND, relative, parsed)
        .ok()
        .flatten()?;
    let serves = serves(relative) && !is_generated(&text);
    let source = Source {
        relative: relative.to_string(),
        path,
        text,
        lines,
        serves,
    };
    Some((source, module))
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
                None => lost.push(name.clone()),
            }
        }
        let index = sources
            .iter()
            .enumerate()
            .map(|(at, source)| (source.path.clone(), at))
            .collect();
        let mut settings = databases::settings(root);
        settings.compares_versions = sources.iter().any(|source| COMPARES.is_match(&source.text));
        let project = Project {
            sources,
            modules,
            settings,
            index,
        };
        (project, lost)
    }

    /// The file of the project an import stands for.
    pub fn imported(&self, from: usize, specifier: &str) -> Option<usize> {
        let found = Modules::shared().followed(specifier, &self.sources[from].path)?;
        self.index.get(&found).copied()
    }
}
