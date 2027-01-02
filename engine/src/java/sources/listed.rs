//! The files `java-review` reads for a Java project, as `adapters/review-rules/engine-rows/listed-files.mts` lists
//! them for all the engine's rules.
use super::selection::{Listing, Module, apart, module_files, path_inside, roots};
use crate::project::glob::Globs;
use std::collections::HashSet;

/// Folders that hold no sources of their own, below a test or constant root.
const SKIPPED: [&str; 6] = [".git", ".gradle", "build", "node_modules", "out", "target"];

/// A file, the part of the rules that reads it, and for the tests of a Spring context the module.
pub struct Listed {
    pub file: String,
    pub part: &'static str,
    pub module: Option<usize>,
}

fn is_kept(file: &str, root: &str) -> bool {
    let prefix = if root == "." { "" } else { root };
    let below = file.strip_prefix(prefix).unwrap_or(file);
    let folders = below.rsplit_once('/').map_or("", |(folders, _)| folders);
    !folders.split('/').any(|folder| SKIPPED.contains(&folder))
}

/// The Java files below `root`, without those `others` own.
fn under(listing: &Listing, root: &str, others: Option<&[String]>) -> Result<Vec<String>, String> {
    let folder = path_inside(&listing.root, root)?;
    let apart = others.map_or_else(Vec::new, |others| apart(&listing.root, &folder, root, others));
    let files = listing.below(&folder)?.into_iter().filter(|file| {
        file.ends_with(".java")
            && is_kept(file, root.trim_end_matches('/'))
            && !apart.iter().any(|inner| listing.root.join(file).starts_with(inner))
    });
    Ok(files.collect())
}

/// The files of the roots, each once, without the excluded ones.
fn of_roots(
    listing: &Listing,
    listed: &[String],
    others: Option<&[String]>,
    excluded: &Globs,
) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    let mut roots = listed.to_vec();
    let mut taken = HashSet::new();
    roots.retain(|root| taken.insert(root.clone()));
    for root in &roots {
        for file in under(listing, root, others)? {
            if seen.insert(file.clone()) && !excluded.is_match(&file) {
                files.push(file);
            }
        }
    }
    Ok(files)
}

fn part(part: &'static str, files: Vec<String>) -> impl Iterator<Item = Listed> {
    files.into_iter().map(move |file| Listed {
        file,
        part,
        module: None,
    })
}

pub fn listed(listing: &Listing, modules: &[Module], excluded: &Globs) -> Result<Vec<Listed>, String> {
    let main_roots: Vec<String> = modules.iter().flat_map(|module| roots(module.sources(false))).collect();
    let test_roots: Vec<String> = modules.iter().flat_map(|module| roots(module.sources(true))).collect();
    let constant_tests = of_roots(listing, &test_roots, Some(&main_roots), excluded)?;
    let constants = if constant_tests.is_empty() {
        Vec::new()
    } else {
        of_roots(listing, &main_roots, Some(&test_roots), excluded)?
    };
    let main: Vec<String> = module_files(listing, modules, excluded, false)?
        .into_iter()
        .map(|(file, _)| file)
        .collect();
    let round_trip_tests = if main.is_empty() {
        Vec::new()
    } else {
        let tests = module_files(listing, modules, excluded, true)?;
        tests.into_iter().map(|(file, _)| file).collect()
    };
    let tests = of_roots(listing, &test_roots, None, excluded)?;
    let mut all: Vec<Listed> = part("main", main)
        .chain(part("test", tests))
        .chain(part("constants", constants))
        .chain(part("constant-tests", constant_tests))
        .chain(part("round-trip-tests", round_trip_tests))
        .collect();
    let mut seen = HashSet::new();
    for (at, module) in modules.iter().enumerate() {
        for file in of_roots(listing, &roots(module.sources(true)), None, excluded)? {
            if seen.insert(file.clone()) {
                all.push(Listed {
                    file,
                    part: "context-tests",
                    module: Some(at),
                });
            }
        }
    }
    Ok(all)
}
