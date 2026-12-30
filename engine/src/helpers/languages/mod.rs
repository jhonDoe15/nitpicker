mod java;
mod rust;
mod typescript;

use super::{Index, Modules, Source};
use crate::engine::report::{self, Reason};
use crate::pass::Opened;
use std::collections::HashSet;
use std::path::PathBuf;

/// The files of one language in the project, for what a file imports from another.
pub struct Listing {
    pub project: PathBuf,
    pub language: String,
    pub files: HashSet<String>,
    pub modules: Modules,
}

pub type Read = Result<Source, String>;

fn text<'a>(file: &Opened<'a>) -> Result<&'a str, String> {
    let bytes = file.bytes().map_err(ToString::to_string)?;
    std::str::from_utf8(bytes).map_err(|_| "stream did not contain valid UTF-8".to_string())
}

pub fn read(listing: &Listing, name: &str, file: &Opened) -> Read {
    let text = text(file)?;
    let one = || match listing.language.as_str() {
        "typescript" => file.script(text, |parsed| typescript::read(listing, name, parsed)),
        "rust" => rust::read(listing, name, text),
        _ => java::read(listing, name, text),
    };
    crate::engine::guard::file("helpers", name, one).and_then(|source| source)
}

/// The index of the files, by their names and what was read of them.
pub fn index(language: &str, read: impl Iterator<Item = (String, Read)>) -> Index {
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
                .push(report::fact_hand_back(&name, Reason::Unparsed, Some(&reason))),
        }
    }
    if language == "java" {
        java::link(&mut index.sources);
    }
    index
}
