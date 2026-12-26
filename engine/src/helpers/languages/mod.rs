mod java;
mod rust;
mod typescript;

use super::{Index, Modules, Source};
use crate::engine::report::{self, Reason};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::Path;

pub struct Listing<'a> {
    pub project: &'a Path,
    pub files: HashSet<&'a str>,
    pub modules: &'a Modules,
}

type Read = Result<Source, String>;

pub fn sources(project: &Path, language: &str, names: &[String], modules: &Modules) -> Index {
    let listing = Listing {
        project,
        files: names.iter().map(String::as_str).collect(),
        modules,
    };
    let read: Vec<(&String, Read)> = names
        .par_iter()
        .map(|name| {
            let text = std::fs::read_to_string(project.join(name)).map_err(|problem| problem.to_string());
            let source = text.and_then(|text| {
                let one = || match language {
                    "typescript" => typescript::read(&listing, name, &text),
                    "rust" => rust::read(&listing, name, &text),
                    _ => java::read(&listing, name, &text),
                };
                crate::engine::guard::file("helpers", name, one).and_then(|source| source)
            });
            (name, source)
        })
        .collect();
    let mut index = Index {
        language: language.to_string(),
        sources: Vec::new(),
        hand_backs: Vec::new(),
    };
    for (name, source) in read {
        match source {
            Ok(source) => index.sources.push(source),
            Err(reason) => index
                .hand_backs
                .push(report::fact_hand_back(name, Reason::Unparsed, Some(&reason))),
        }
    }
    if language == "java" {
        java::link(&mut index.sources);
    }
    index
}
