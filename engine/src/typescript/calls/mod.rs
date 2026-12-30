mod callers;
pub(in crate::typescript) mod link;
mod scan;
mod sites;
mod uses;

use crate::context::calls::Facts;
use crate::engine::report::{self, Reason};
use crate::pass::{Opened, opened};
use crate::typescript::context::Package;
use crate::typescript::context::module::{self, Export};
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const PASS: &str = "call-sites";

pub struct Request<'r> {
    pub project: &'r Path,
    pub files: Vec<String>,
    pub packages: Vec<Package>,
    pub tests: Vec<String>,
    pub entries: Vec<String>,
    /// Files outside the list that may import the functions.
    pub callers: Vec<String>,
}

fn parsed(file: &super::ParsedFile) -> Result<(), String> {
    if file.panicked || !file.errors.is_empty() {
        return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
    }
    Ok(())
}

fn text_of(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes))
}

/// What a listed file says, or the line that hands it back, with its name and text.
pub type Read = Result<scan::Scanned, (Value, String, String)>;

/// Reads a listed file, given what it exports when that is known already.
pub fn read(relative: &str, test: bool, opened: &Opened, exports: Option<&[Export]>) -> Read {
    let inside = crate::context::command::inside(relative);
    let bytes = opened.bytes().ok().filter(|_| inside);
    let text = bytes.map(crate::engine::encoding::typescript_lossy).unwrap_or_default();
    let lost = |detail: &str, text: String| {
        let hand_back = report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
        Err((hand_back, relative.to_string(), text))
    };
    if !inside || !Path::new(opened.path()).is_file() {
        return lost("cannot read", text);
    }
    let scanned = crate::engine::guard::file(PASS, relative, || {
        opened.script(&text, |file| {
            let exports = || exports.map_or_else(|| module::of(file, relative).exports, <[Export]>::to_vec);
            parsed(file).map(|()| scan::file(file, &file.nodes().semantic, relative, test, exports()))
        })
    });
    match scanned.and_then(|scanned| scanned) {
        Ok(scanned) => Ok(scanned),
        Err(reason) => lost(&reason, text),
    }
}

/// Reads the listed files that `known` has no reading of.
pub fn read_all(request: &Request, known: &mut HashMap<String, Read>) -> Vec<Read> {
    let tests: HashSet<&str> = request.tests.iter().map(String::as_str).collect();
    let known: Vec<Option<Read>> = request.files.iter().map(|relative| known.remove(relative)).collect();
    let files = request.files.par_iter().zip(known);
    let read = files.map(|(relative, known)| {
        let path = request.project.join(relative);
        known.unwrap_or_else(|| {
            opened(&path, |file| {
                read(relative, tests.contains(relative.as_str()), file, None)
            })
        })
    });
    read.collect()
}

pub fn facts(request: &Request, read: Vec<Read>) -> (Facts, Vec<Value>) {
    let (mut scanned, mut hand_backs, mut lost) = (Vec::new(), Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(file) => scanned.push(file),
            Err((hand_back, file, text)) => {
                hand_backs.push(hand_back);
                lost.push((file, text));
            }
        }
    }
    let outside: Vec<callers::Outside> = request
        .callers
        .par_iter()
        .map(|file| callers::read(request.project, file))
        .collect();
    let mut scripts = Vec::new();
    for file in outside {
        scripts.extend(file.scripts);
        lost.extend(file.lost);
    }
    (link::facts(request, &scanned, &scripts, &lost), hand_backs)
}
