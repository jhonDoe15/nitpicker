mod members;
pub(crate) mod module;
mod shapes;
mod surface;

use crate::context::command::Model;
use crate::engine::report::{self, Reason};
use crate::pass::{Opened, opened};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const PASS: &str = "context";

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Package {
    pub name: String,
    pub dir: String,
    #[serde(default)]
    pub entries: Vec<String>,
    #[serde(default)]
    pub unmapped: bool,
}

/// The declarations of a file, or the line that hands it back, with its name.
pub type Read = Result<module::Module, (Value, String)>;

fn under(file: &str, dir: &str) -> bool {
    dir.is_empty() || file.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

fn folder(file: &str) -> String {
    file.rsplit_once('/')
        .map_or_else(|| "./".to_string(), |(folder, _)| format!("{folder}/"))
}

fn owner<'p>(file: &str, packages: &'p [Package]) -> Option<&'p Package> {
    packages
        .iter()
        .filter(|package| under(file, &package.dir))
        .max_by_key(|package| package.dir.len())
}

fn unit<'p>(file: &str, packages: &'p [Package], published: &HashSet<&str>) -> Option<&'p Package> {
    owner(file, packages).filter(|package| published.contains(package.name.as_str()))
}

fn published<'p>(packages: &'p [Package], modules: &[module::Module], lost: &[String]) -> HashSet<&'p str> {
    let exporting: HashSet<&str> = modules
        .iter()
        .filter(|module| !module.exports.is_empty())
        .map(|module| module.units.file.as_str())
        .chain(lost.iter().map(String::as_str))
        .collect();
    packages
        .iter()
        .filter(|package| package.unmapped || package.entries.iter().any(|entry| exporting.contains(entry.as_str())))
        .map(|package| package.name.as_str())
        .collect()
}

pub fn read(relative: &str, opened: &Opened) -> Read {
    let lost = |detail: &str| {
        Err((
            report::fact_hand_back(relative, Reason::Unparsed, Some(detail)),
            relative.to_string(),
        ))
    };
    if !crate::context::command::inside(relative) {
        return lost("outside the project");
    }
    let bytes = opened.bytes().ok();
    let Some(text) = bytes.and_then(|bytes| crate::engine::encoding::typescript_text(bytes).ok()) else {
        return lost("cannot read");
    };
    let parsed = crate::engine::guard::file(PASS, relative, || {
        opened.script(&text, |file| {
            if file.panicked || !file.errors.is_empty() {
                return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
            }
            Ok(module::of(file, relative))
        })
    });
    match parsed.and_then(|module| module) {
        Ok(module) => Ok(module),
        Err(reason) => lost(&reason),
    }
}

/// Reads the files that `known` has no reading of.
pub fn read_all(project: &Path, names: &[String], known: &mut HashMap<String, Read>) -> Vec<Read> {
    let known: Vec<Option<Read>> = names.iter().map(|relative| known.remove(relative)).collect();
    let files = names.par_iter().zip(known);
    let read = files
        .map(|(relative, known)| known.unwrap_or_else(|| opened(&project.join(relative), |file| read(relative, file))));
    read.collect()
}

pub fn model(project: &Path, read: Vec<Read>, packages: &[Package]) -> Model {
    let mut modules = Vec::new();
    let mut hand_backs = Vec::new();
    let mut lost = Vec::new();
    for result in read {
        match result {
            Ok(module) => modules.push(module),
            Err((hand_back, file)) => {
                hand_backs.push(hand_back);
                lost.push(file);
            }
        }
    }
    let published = published(packages, &modules, &lost);
    let name = |file: &str| unit(file, packages, &published).map_or_else(|| folder(file), |found| found.name.clone());
    let mut incomplete: HashSet<String> = lost.iter().map(|file| name(file)).collect();
    incomplete.extend(
        packages
            .iter()
            .filter(|package| package.unmapped)
            .map(|package| package.name.clone()),
    );
    for module in &mut modules {
        module.units.package = name(&module.units.file);
    }
    let folders: HashSet<String> = modules
        .iter()
        .filter(|module| unit(&module.units.file, packages, &published).is_none())
        .map(|module| module.units.file.clone())
        .collect();
    let entries = packages
        .iter()
        .filter(|package| published.contains(package.name.as_str()))
        .flat_map(|package| package.entries.iter().cloned())
        .collect();
    surface::publish(project, &mut modules, &entries, &folders);
    Model {
        units: modules.into_iter().map(|module| module.units).collect(),
        hand_backs,
        incomplete,
    }
}
