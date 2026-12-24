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
    /// Files that may call the functions and are only searched for their names.
    pub callers: Vec<String>,
}

type Read = Result<scan::Scanned, (Value, String, String)>;

fn read(project: &Path, relative: &str, test: bool) -> Read {
    let path = project.join(relative);
    let inside = crate::context::command::inside(relative);
    let text = if inside { std::fs::read_to_string(&path).unwrap_or_default() } else { String::new() };
    let lost = |detail: &str, text: String| {
        let hand_back = report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
        Err((hand_back, relative.to_string(), text))
    };
    if !inside || !path.is_file() {
        return lost("cannot read", text);
    }
    let parsed = crate::engine::guard::file(PASS, relative, || {
        super::with_parsed(&path.to_string_lossy(), &text, |file| {
            if file.panicked || !file.errors.is_empty() {
                return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
            }
            Ok(scan::file(file, relative, test))
        })
    });
    match parsed.and_then(|scanned| scanned) {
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
    lost.extend(request.callers.par_iter().filter_map(|file| callers::searched(request.project, file)).collect::<Vec<_>>());
    (link::facts(request, scanned, &lost), hand_backs)
}
