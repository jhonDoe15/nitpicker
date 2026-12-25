//! The files a parent tsconfig's ambient files load, sorted once per run into those that every package needs and
//! those that matter only beside a module or without a library.
pub(super) mod listed;
pub(super) mod order;

use super::facts::{self, Facts};
use super::packages::{self, Homes};
use crate::typescript::resolve::{is_builtin, pattern_matches};
use order::Order;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

/// What makes a file matter to a program.
#[derive(Debug, PartialEq)]
pub(super) enum Need {
    Always,
    /// The program has a file of one of these packages.
    Package(HashSet<String>),
    /// The program lacks this library.
    NoLibrary(String),
}

pub(super) struct Graph {
    /// The files of the graph as the compiler names them, in program order.
    pub files: Vec<String>,
    /// What each file that can matter needs, in program order. A file that is not named here changes nothing.
    pub needs: Vec<(usize, Vec<Need>)>,
    /// The type packages the files ask for by name.
    pub types: HashSet<String>,
    /// The package of each file.
    pub homes: Vec<Option<String>>,
    pub order: Order,
}

pub(super) fn normalized(path: &Path) -> String {
    let mut parts = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => drop(parts.pop()),
            Component::CurDir => {}
            other => parts.push(other),
        }
    }
    parts.to_string_lossy().replace('\\', "/")
}

/// Whether a script's `declare module` or a `paths` pattern stands for the specifier. `*` alone stands for every one.
fn is_named(specifier: &str, mut patterns: impl Iterator<Item = impl AsRef<str>>) -> bool {
    patterns.any(|pattern| pattern.as_ref() == "*" || pattern_matches(pattern.as_ref(), specifier))
}

/// The packages whose exports each package passes on, or none when it passes on a module that nothing places.
type Passed = HashMap<String, Option<HashSet<String>>>;

struct Known<'k> {
    declared: HashSet<&'k str>,
    mapped: &'k [String],
    homes: Homes,
}

impl Known<'_> {
    /// The packages a specifier written in the file can stand for, or none when that is not known.
    fn placed(&mut self, specifier: &str, file: &str) -> Option<HashSet<String>> {
        let folder = Path::new(file).parent().unwrap_or(Path::new(""));
        if specifier.starts_with('.') {
            return self
                .homes
                .of(&normalized(&folder.join(specifier)))
                .map(|home| HashSet::from([home]));
        }
        let elsewhere = is_builtin(specifier)
            || is_named(specifier, self.declared.iter())
            || is_named(specifier, self.mapped.iter());
        if elsewhere {
            None
        } else {
            packages::candidates(specifier, folder, &mut self.homes)
        }
    }

    fn passed(&mut self, files: &[String], facts: &[Facts]) -> Passed {
        let mut passed = Passed::new();
        for (file, facts) in files.iter().zip(facts) {
            let Some(home) = self.homes.of(file) else { continue };
            for specifier in &facts.passes {
                let placed = self.placed(specifier, file);
                let known = passed.entry(home.clone()).or_insert_with(|| Some(HashSet::new()));
                *known = known
                    .take()
                    .zip(placed)
                    .map(|(known, placed)| known.into_iter().chain(placed).collect());
            }
        }
        passed
    }

    /// A module of the file's own package can pass on another one of it, so the whole package counts as augmented,
    /// and with it every package whose exports it passes on.
    fn need_of(&mut self, specifier: &str, file: &str, passed: &Passed) -> Need {
        self.placed(specifier, file)
            .and_then(|names| reached(names, passed))
            .map_or(Need::Always, Need::Package)
    }
}

/// These packages and those whose exports they pass on, or none when one of them passes on a module nothing places.
fn reached(start: HashSet<String>, passed: &Passed) -> Option<HashSet<String>> {
    let mut pending: Vec<String> = start.iter().cloned().collect();
    let mut found = start;
    while let Some(name) = pending.pop() {
        let Some(next) = passed.get(&name) else { continue };
        for next in next.as_ref()? {
            if found.insert(next.clone()) {
                pending.push(next.clone());
            }
        }
    }
    Some(found)
}

fn needs_of(files: &[String], facts: &[Facts], known: &mut Known) -> Vec<(usize, Vec<Need>)> {
    let passed = known.passed(files, facts);
    let mut needs = Vec::new();
    for (at, (file, facts)) in files.iter().zip(facts).enumerate() {
        let mut found: Vec<Need> = facts.libs.iter().map(|lib| Need::NoLibrary(lib.clone())).collect();
        found.extend(
            facts
                .augments
                .iter()
                .map(|specifier| known.need_of(specifier, file, &passed)),
        );
        if facts.global || found.contains(&Need::Always) {
            found = vec![Need::Always];
        }
        if !found.is_empty() {
            needs.push((at, found));
        }
    }
    needs
}

impl Graph {
    /// The files without the compiler's own libraries, which every program loads by itself. `mapped` holds the `paths`
    /// patterns of the config they were listed with.
    pub fn of(files: Vec<String>, mapped: &[String]) -> Graph {
        let facts: Vec<Facts> = files.par_iter().map(|file| facts::of(file)).collect();
        let declared = facts
            .iter()
            .flat_map(|facts| facts.declares.iter().map(String::as_str))
            .collect();
        let mut known = Known {
            declared,
            mapped,
            homes: Homes::default(),
        };
        let needs = needs_of(&files, &facts, &mut known);
        let homes = files.iter().map(|file| known.homes.of(file)).collect();
        let loads: Vec<&[String]> = facts.iter().map(|facts| facts.loads.as_slice()).collect();
        let order = Order::of(&files, &loads);
        let types = facts.into_iter().flat_map(|facts| facts.types).collect();
        Graph {
            files,
            needs,
            types,
            homes,
            order,
        }
    }
}
