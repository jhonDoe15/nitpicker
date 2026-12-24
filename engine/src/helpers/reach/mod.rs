mod cycles;
mod modules;
mod rules;

use super::{Index, Row, Source};
use serde::Serialize;
use std::collections::HashMap;

pub use modules::{Module, Modules};

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "may", rename_all = "kebab-case")]
pub enum Answer {
    Yes { import: Option<String> },
    No { reason: &'static str },
    Unknown { reason: &'static str },
}

pub struct Reach<'a> {
    pub language: &'a str,
    pub modules: &'a Modules,
    pub sources: HashMap<&'a str, &'a Source>,
    pub imports: cycles::Graph<'a>,
}

impl<'a> Reach<'a> {
    pub fn new(index: &'a Index, modules: &'a Modules) -> Self {
        let sources: HashMap<&str, &Source> =
            index.sources.iter().map(|source| (source.file.as_str(), source)).collect();
        let imports = cycles::Graph::new(&index.language, &index.sources);
        Reach { language: &index.language, modules, sources, imports }
    }

    pub fn ask(&self, from: &str, helper: &Row) -> Answer {
        let (Some(from), Some(target)) = (self.sources.get(from), self.sources.get(helper.file.as_str())) else {
            return Answer::Unknown { reason: "file-not-indexed" };
        };
        rules::ask(self, from, target, helper)
    }
}
