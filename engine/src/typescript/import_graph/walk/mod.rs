//! The files of a cruise and what each imports, in the order dependency-cruiser lists them: depth first from the
//! sources, each file with the names it could not or was not to follow right behind it.
pub mod dependencies;
mod manifests;
mod names;
mod resolution;
pub mod types;

use super::conversation::{Answer, Ask, Question};
use super::request::Cruise;
use crate::typescript::imports::gather::walk as sources;
use dependencies::{Dependency, Extracted, Files};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What a module name leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolution {
    pub resolved: String,
    pub core_module: bool,
    pub could_not_resolve: bool,
    pub followable: bool,
}

#[derive(Clone, Debug)]
pub struct Module {
    pub source: String,
    pub dependencies: Vec<Dependency>,
}

pub struct Graph {
    pub modules: Vec<Module>,
    /// The files dependency-cruiser read, in the order the walk came to them.
    pub handed_over: Vec<String>,
}

/// The files that the patterns of the command line name, folders followed down, in JavaScript's order of text.
fn starts(cruise: &Cruise) -> Result<Vec<String>, String> {
    let filters = sources::Filters {
        skip: [&cruise.options.exclude.path, &cruise.options.do_not_follow]
            .into_iter()
            .flatten()
            .collect(),
        include_only: cruise.options.include_only.as_ref(),
        extensions: cruise.request.scannable.iter().map(String::as_str).collect(),
    };
    let mut files = Vec::new();
    for pattern in &cruise.request.patterns {
        let path = cruise.base().join(pattern);
        let found = std::fs::metadata(&path).map_err(|error| format!("{pattern}: {error}"))?;
        if found.is_dir() {
            let prefix = if pattern == "." {
                String::new()
            } else {
                format!("{pattern}/")
            };
            sources::directory(&path, &prefix, &filters, &mut files)?;
        } else {
            files.push(pattern.clone());
        }
    }
    files.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    Ok(files)
}

struct Walk<'c, 'a> {
    files: Files<'c>,
    ask: &'a mut Ask<'a>,
    found: HashMap<String, Vec<Dependency>>,
    handed_over: HashSet<String>,
}

impl Walk<'_, '_> {
    /// The dependencies dependency-cruiser finds in each of the files.
    fn hand_over(&mut self, files: Vec<String>) -> Result<(), String> {
        if files.is_empty() {
            return Ok(());
        }
        let questions = files.iter().map(|file| Question::File(file)).collect();
        for (file, answer) in files.iter().zip((self.ask)(questions)?) {
            let Answer::File { dependencies } = answer else {
                return Err(format!("no dependencies for {file}"));
            };
            self.handed_over.insert(file.clone());
            self.found.insert(file.clone(), dependencies);
        }
        Ok(())
    }

    /// Names the engine does not look up itself are asked for together. A file one of whose names dependency-cruiser
    /// cannot look up either is handed over whole, so it fails the way it does there.
    fn look_up(&mut self, extracted: &mut [(String, Extracted)]) -> Result<Vec<String>, String> {
        let questions: Vec<Question> = extracted
            .iter()
            .flat_map(|(file, extracted)| {
                let open = extracted.iter().filter(|(_, resolution)| resolution.is_none());
                open.map(move |(dependency, _)| Question::Name { file, dependency })
            })
            .collect();
        if questions.is_empty() {
            return Ok(Vec::new());
        }
        let mut answers = (self.ask)(questions)?.into_iter();
        let mut failed = Vec::new();
        for (file, extracted) in extracted {
            for (dependency, resolution) in extracted.iter_mut().filter(|(_, resolution)| resolution.is_none()) {
                match answers.next() {
                    Some(Answer::Name {
                        resolution: found,
                        kinds,
                    }) => {
                        dependency.dependency_types = kinds;
                        *resolution = Some((found, true));
                    }
                    _ => failed.push(file.clone()),
                }
            }
        }
        failed.dedup();
        Ok(failed)
    }

    fn read(&mut self, batch: &[String]) -> Result<(), String> {
        let files = &self.files;
        let read: Vec<Result<Extracted, String>> = batch.par_iter().map(|file| files.extract(file)).collect();
        let (mut extracted, mut unread) = (Vec::new(), Vec::new());
        for (file, read) in batch.iter().zip(read) {
            match read {
                Ok(read) => extracted.push((file.clone(), read)),
                Err(_) => unread.push(file.clone()),
            }
        }
        let failed = self.look_up(&mut extracted)?;
        unread.extend(failed.iter().cloned());
        for (file, extracted) in extracted {
            if failed.contains(&file) {
                continue;
            }
            match self.files.finished(&file, extracted) {
                Ok(dependencies) => {
                    self.found.insert(file, dependencies);
                }
                Err(_) => unread.push(file),
            }
        }
        self.hand_over(unread)
    }

    /// Reads the files and whatever they lead to.
    fn follow(&mut self, starts: &[String]) -> Result<(), String> {
        let mut queued: HashSet<String> = HashSet::new();
        let mut batch: Vec<String> = starts
            .iter()
            .filter(|file| queued.insert((*file).clone()))
            .cloned()
            .collect();
        while !batch.is_empty() {
            self.read(&batch)?;
            let mut next = Vec::new();
            for dependency in batch.iter().flat_map(|file| &self.found[file]) {
                if dependency.is_followed() && queued.insert(dependency.resolved.clone()) {
                    next.push(dependency.resolved.clone());
                }
            }
            batch = next;
        }
        Ok(())
    }

    fn graph(mut self, starts: &[String]) -> Graph {
        let mut graph = Graph {
            modules: Vec::new(),
            handed_over: Vec::new(),
        };
        let mut listed: HashSet<String> = HashSet::new();
        for start in starts {
            let mut open = vec![start.clone()];
            while let Some(source) = open.pop() {
                let Some(dependencies) = self.found.remove(&source) else {
                    continue;
                };
                if self.handed_over.contains(&source) {
                    graph.handed_over.push(source.clone());
                }
                let followed = dependencies.iter().rev().filter(|dependency| dependency.is_followed());
                open.extend(followed.map(|dependency| dependency.resolved.clone()));
                add(&mut graph.modules, &mut listed, Module { source, dependencies });
            }
        }
        graph
    }
}

/// Lists the module, then a module without dependencies for each name it leads to that is not followed and not listed.
fn add(modules: &mut Vec<Module>, listed: &mut HashSet<String>, module: Module) {
    let left: Vec<String> = module
        .dependencies
        .iter()
        .filter(|dependency| !dependency.followable && !listed.contains(&dependency.resolved))
        .map(|dependency| dependency.resolved.clone())
        .collect();
    listed.insert(module.source.clone());
    modules.push(module);
    for source in left {
        listed.insert(source.clone());
        modules.push(Module {
            source,
            dependencies: Vec::new(),
        });
    }
}

/// `exclude.dynamic` takes out the dependencies whose `dynamic` is the value it has.
fn without_dynamic(modules: &mut [Module], excluded: &serde_json::Value) {
    for module in modules {
        module
            .dependencies
            .retain(|dependency| excluded.as_bool() != Some(dependency.dynamic));
    }
}

pub fn graph<'a>(cruise: &Cruise, ask: &'a mut Ask<'a>) -> Result<Graph, String> {
    let starts = starts(cruise)?;
    let mut walk = Walk {
        files: Files::new(cruise),
        ask,
        found: HashMap::new(),
        handed_over: HashSet::new(),
    };
    walk.follow(&starts)?;
    let mut graph = walk.graph(&starts);
    if let Some(dynamic) = &cruise.options.exclude.dynamic {
        without_dynamic(&mut graph.modules, dynamic);
    }
    Ok(graph)
}

/// The folder of a file whose path is relative to `base`.
fn folder_of(base: &Path, file: &str) -> std::path::PathBuf {
    base.join(Path::new(file).parent().unwrap_or(Path::new("")))
}
