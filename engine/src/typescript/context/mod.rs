mod members;
mod module;
mod shapes;
mod surface;

use crate::context::command::Model;
use crate::engine::report::{self, Reason};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

const PASS: &str = "context";

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Package {
    pub name: String,
    pub dir: String,
    #[serde(default)]
    pub entries: Vec<String>,
}

type Read = Result<module::Module, (Value, String)>;

fn under(file: &str, dir: &str) -> bool {
    dir.is_empty() || file.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

fn folder(file: &str) -> String {
    file.rsplit_once('/').map_or_else(|| "./".to_string(), |(folder, _)| format!("{folder}/"))
}

fn published<'p>(file: &str, packages: &'p [Package]) -> Option<&'p Package> {
    let owner = packages.iter().filter(|package| under(file, &package.dir)).max_by_key(|package| package.dir.len());
    owner.filter(|package| !package.entries.is_empty())
}

fn package_of(file: &str, packages: &[Package]) -> String {
    published(file, packages).map_or_else(|| folder(file), |package| package.name.clone())
}

fn read(project: &Path, relative: &str, packages: &[Package]) -> Read {
    let package = package_of(relative, packages);
    let lost = |detail: &str| {
        Err((report::fact_hand_back(relative, Reason::Unparsed, Some(detail)), package.clone()))
    };
    if !crate::context::command::inside(relative) {
        return lost("outside the project");
    }
    let path = project.join(relative);
    let Ok(text) = std::fs::read_to_string(&path) else { return lost("cannot read") };
    let parsed = crate::engine::guard::file(PASS, relative, || {
        super::with_parsed(&path.to_string_lossy(), &text, |file| {
            if file.panicked || !file.errors.is_empty() {
                return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
            }
            Ok(module::of(file, relative, package.clone()))
        })
    });
    match parsed.and_then(|module| module) {
        Ok(module) => Ok(module),
        Err(reason) => lost(&reason),
    }
}

pub fn model(project: &Path, names: &[String], packages: &[Package]) -> Model {
    let read: Vec<Read> = names.par_iter().map(|relative| read(project, relative, packages)).collect();
    let mut modules = Vec::new();
    let mut hand_backs = Vec::new();
    let mut incomplete = HashSet::new();
    for result in read {
        match result {
            Ok(module) => modules.push(module),
            Err((hand_back, package)) => {
                hand_backs.push(hand_back);
                incomplete.insert(package);
            }
        }
    }
    let entries = modules
        .iter()
        .filter_map(|module| published(&module.units.file, packages))
        .flat_map(|package| package.entries.iter().cloned())
        .collect();
    let folders: HashSet<String> = modules
        .iter()
        .filter(|module| published(&module.units.file, packages).is_none())
        .map(|module| module.units.file.clone())
        .collect();
    surface::publish(project, &mut modules, &entries, &folders);
    Model { units: modules.into_iter().map(|module| module.units).collect(), hand_backs, incomplete }
}
