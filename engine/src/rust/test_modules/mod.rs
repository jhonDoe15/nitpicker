//! Which files hold only test code: those of a module that some file declares under `#[cfg(test)]` and that nothing
//! else brings into production code. A module path is the file it names without `.rs` and without a last `mod`.
mod declared;
#[cfg(test)]
mod tests;
mod written;

use crate::engine::source::read_text;
use crate::rust::crates::listed::Listed;
use declared::Found;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const PASS: &str = "test-modules";

#[derive(Default, PartialEq)]
pub struct TestModules {
    test: HashSet<PathBuf>,
    production: HashSet<PathBuf>,
}

/// A listed file: its module path, whether production code starts in it (a crate root that is no test
/// target), and what it declares.
struct Source {
    module: PathBuf,
    root: bool,
    found: Found,
}

impl TestModules {
    pub fn of(files: &[Listed]) -> TestModules {
        TestModules::among(&files.par_iter().map(|listed| source(listed, true)).collect::<Vec<_>>())
    }

    /// `of` for a caller that reads the files for nothing else: only files that can declare a module are parsed,
    /// and each is dropped once it is read.
    pub fn alone(files: Vec<Listed>) -> TestModules {
        let named = |listed: &Listed| read_text(&listed.path).is_some_and(|text| written::declares(&text));
        TestModules::among(
            &files
                .into_par_iter()
                .map(|listed| source(&listed, named(&listed)))
                .collect::<Vec<_>>(),
        )
    }

    fn among(sources: &[Source]) -> TestModules {
        let loaders: HashSet<&str> = sources
            .iter()
            .flat_map(|source| &source.found.loaders)
            .map(String::as_str)
            .collect();
        let mut known = TestModules::default();
        loop {
            let next = known.widened(sources, &loaders);
            if next == known {
                return known;
            }
            known = next;
        }
    }

    /// One step on: what a file of a test module known so far declares brings nothing into production code.
    fn widened(&self, sources: &[Source], loaders: &HashSet<&str>) -> TestModules {
        let mut production = HashSet::new();
        for source in sources {
            if source.root {
                production.insert(source.module.clone());
            }
            if !self.within(&source.module) {
                production.extend(source.found.production.iter().cloned());
                let handed = source
                    .found
                    .handed
                    .iter()
                    .filter(|(name, _)| loaders.contains(name.as_str()));
                production.extend(handed.map(|(_, module)| module.clone()));
            }
        }
        let marked = sources.iter().flat_map(|source| &source.found.test);
        TestModules {
            test: marked.filter(|module| !production.contains(*module)).cloned().collect(),
            production,
        }
    }

    pub fn holds(&self, path: &Path) -> bool {
        self.within(&module_of(path))
    }

    /// The nearest declared module at or above the path decides.
    fn within(&self, module: &Path) -> bool {
        module
            .ancestors()
            .find_map(|at| {
                if self.production.contains(at) {
                    Some(false)
                } else {
                    self.test.contains(at).then_some(true)
                }
            })
            .unwrap_or(false)
    }
}

fn module_of(path: &Path) -> PathBuf {
    let module = crate::rust::crates::normal(path).with_extension("");
    if module.ends_with("mod") {
        module.parent().map(Path::to_path_buf).unwrap_or(module)
    } else {
        module
    }
}

fn source(listed: &Listed, declares: bool) -> Source {
    let path = crate::rust::crates::normal(&listed.path);
    let package = crate::rust::crates::manifest::of(&path);
    let crate_root = package
        .as_ref()
        .is_some_and(|package| package.crates.iter().any(|held| held.root == path));
    let for_tests = package.is_some_and(|package| crate::rust::crates::manifest::for_tests(&package, &path));
    let read = || declares.then(|| declared::of(listed, &path, crate_root)).flatten();
    let mut found = crate::engine::guard::file(PASS, &listed.shown, read)
        .ok()
        .flatten()
        .unwrap_or_default();
    if for_tests {
        found.production.clear();
        found.handed.clear();
    }
    Source {
        module: module_of(&path),
        root: crate_root && !for_tests,
        found,
    }
}
