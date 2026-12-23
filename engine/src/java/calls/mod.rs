mod declared;
mod refuse;
mod sites;
mod uses;
mod values;

use crate::context::calls::Facts;
use crate::engine::report::{Reason, fact_hand_back};
use crate::engine::source::SourceFile;
use crate::engine::{Language, Options};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::FileScope;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Request<'a> {
    pub project: &'a Path,
    pub files: Vec<String>,
    pub tests: Vec<String>,
    pub entries: Vec<String>,
    pub published: Vec<String>,
    pub other: Vec<String>,
    pub library: Vec<String>,
    pub options: Options,
}

pub struct Unit {
    pub relative: String,
    pub file: SourceFile,
    pub scope: FileScope,
    pub test: bool,
}

struct Read {
    units: Vec<Unit>,
    broken: Vec<(String, String)>,
}

fn read(request: &Request) -> Read {
    let tests: HashSet<&str> = request.tests.iter().map(String::as_str).collect();
    let read: Vec<Result<Unit, (String, String)>> = request
        .files
        .par_iter()
        .map(|relative| {
            let path: PathBuf = request.project.join(relative);
            let java = crate::java::Java;
            let parsed = crate::engine::runner::parse_in(&path, &java, request.options.encoding)
                .filter(|file| crate::engine::guard::within_limit(&file.tree));
            match parsed {
                Some(file) if !java.broken(&file) => Ok(Unit {
                    relative: relative.clone(),
                    scope: FileScope::of(&file),
                    test: tests.contains(relative.as_str()),
                    file,
                }),
                _ => Err((relative.clone(), std::fs::read_to_string(&path).unwrap_or_default())),
            }
        })
        .collect();
    let (mut units, mut broken) = (Vec::new(), Vec::new());
    for one in read {
        match one {
            Ok(unit) => units.push(unit),
            Err(lost) => broken.push(lost),
        }
    }
    Read { units, broken }
}

pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == '$'))
        .filter(|word| !word.is_empty())
}

pub fn facts(request: &Request) -> (Facts, Vec<serde_json::Value>) {
    let read = read(request);
    let files: Vec<SourceFile> = read.units.iter().map(|unit| unit.file.clone()).collect();
    let project: JavaProject = crate::java::types::project::build(&files, &request.options);
    let declared = declared::of(&project, request, &read.units);
    let found: Vec<sites::Found> =
        read.units.par_iter().map(|unit| sites::of(&project, request, unit, &declared)).collect();
    let mut mentioned: HashMap<&str, &'static str> = HashMap::new();
    let listed: Vec<String> = request
        .other
        .par_iter()
        .map(|file| std::fs::read_to_string(request.project.join(file)).unwrap_or_default())
        .collect();
    for text in &listed {
        mentioned.extend(words(text).map(|word| (word, "named in another file")));
    }
    for (_, text) in &read.broken {
        mentioned.extend(words(text).map(|word| (word, "named by a file that was not read")));
    }
    let facts = refuse::link(declared, found, &mentioned);
    let hand_backs = read.broken.iter().map(|(file, _)| fact_hand_back(file, Reason::Unparsed, None)).collect();
    (facts, hand_backs)
}
