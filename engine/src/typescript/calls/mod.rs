mod callers;
pub(in crate::typescript) mod link;
mod scan;
mod sites;
mod uses;

use crate::context::calls::Facts;
use crate::engine::report::{self, Reason};
use crate::typescript::context::Package;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::HashSet;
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

type Read = Result<scan::Scanned, (Value, String, String)>;

fn read(project: &Path, relative: &str, test: bool) -> Read {
    let path = project.join(relative);
    let inside = crate::context::command::inside(relative);
    let text = if inside {
        text_of(&path).unwrap_or_default()
    } else {
        String::new()
    };
    let lost = |detail: &str, text: String| {
        let hand_back = report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
        Err((hand_back, relative.to_string(), text))
    };
    if !inside || !path.is_file() {
        return lost("cannot read", text);
    }
    let scanned = crate::engine::guard::file(PASS, relative, || {
        super::with_parsed(&path.to_string_lossy(), &text, |file| {
            parsed(file).map(|()| scan::file(file, relative, test))
        })
    });
    match scanned.and_then(|scanned| scanned) {
        Ok(scanned) => Ok(scanned),
        Err(reason) => lost(&reason, text),
    }
}

pub fn facts(request: &Request) -> (Facts, Vec<Value>) {
    let tests: HashSet<&str> = request.tests.iter().map(String::as_str).collect();
    let read: Vec<Read> = request
        .files
        .par_iter()
        .map(|relative| read(request.project, relative, tests.contains(relative.as_str())))
        .collect();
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
