mod declared;
mod macros;
pub(crate) mod sites;
mod uses;
mod values;

use crate::context::calls::Facts;
use crate::engine::report::{Reason, fact_hand_back};
use crate::engine::source::SourceFile;
use crate::engine::{self, Language};
use crate::rust::Rust;
use crate::rust::context::Listed;
use crate::rust::test_modules::TestModules;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const PASS: &str = "call-sites";

pub struct Request<'a> {
    pub project: &'a Path,
    pub files: Vec<String>,
    pub tests: Vec<String>,
    pub entries: Vec<String>,
    pub published: Vec<String>,
    pub other: Vec<String>,
}

pub struct Unit {
    pub relative: String,
    pub source: Listed,
    pub module: Option<String>,
    pub root: Option<String>,
    pub test: bool,
}

fn lossy(path: &Path) -> String {
    String::from_utf8_lossy(&crate::cli::args::read_bytes(&path.to_string_lossy())).into_owned()
}

fn whole(source: &Listed) -> Option<&SourceFile> {
    source
        .file()
        .filter(|file| engine::guard::within_limit(&file.tree))
        .filter(|file| !Rust.broken(file))
}

fn module_of(path: &Path) -> (Option<String>, Option<String>) {
    let Some(name) = crate::rust::crates::module_name(path).filter(|_| crate::rust::crates::located(path)) else {
        return (None, None);
    };
    let (Some(open), Some(close)) = (name.find('['), name.find(']')) else {
        return (Some(name), None);
    };
    (
        Some(format!("{}{}", &name[..open], &name[close + 1..])),
        Some(name[open + 1..close].to_string()),
    )
}

fn units(request: &Request) -> Vec<Unit> {
    let sources: Vec<Listed> = request
        .files
        .iter()
        .map(|file| Listed::new(request.project.join(file), file.clone()))
        .collect();
    let tested = TestModules::of(&sources);
    let listed: HashSet<&str> = request.tests.iter().map(String::as_str).collect();
    request
        .files
        .par_iter()
        .zip(sources)
        .map(|(relative, source)| {
            let (module, root) = module_of(&source.path);
            let test = listed.contains(relative.as_str()) || tested.holds(&source.path);
            Unit {
                relative: relative.clone(),
                module,
                root,
                test,
                source,
            }
        })
        .collect()
}

pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .filter(|word| !word.is_empty())
}

pub fn facts(request: &Request) -> (Facts, Vec<serde_json::Value>) {
    let units = units(request);
    let read: Vec<Option<declared::Items>> = units
        .par_iter()
        .map(|unit| {
            let found = || whole(&unit.source).map(|file| declared::of(request, unit, file));
            engine::guard::file(PASS, &unit.relative, found).ok().flatten()
        })
        .collect();
    let mut lost: HashSet<usize> = read
        .iter()
        .enumerate()
        .filter(|(_, one)| one.is_none())
        .map(|(at, _)| at)
        .collect();
    let table = declared::table(read.into_iter().flatten().collect());
    let walked: Vec<(usize, Option<sites::Found>)> = units
        .par_iter()
        .enumerate()
        .filter(|(at, _)| !lost.contains(at))
        .map(|(at, unit)| {
            let found = || whole(&unit.source).map(|file| sites::of(unit, file, &table));
            (at, engine::guard::file(PASS, &unit.relative, found).ok().flatten())
        })
        .collect();
    let mut found = Vec::new();
    for (at, one) in walked {
        match one {
            Some(one) => found.push(one),
            None => {
                lost.insert(at);
            }
        }
    }
    let mut lost: Vec<usize> = lost.into_iter().collect();
    lost.sort_unstable();
    let mut mentioned: HashMap<String, &'static str> = HashMap::new();
    for file in &request.other {
        let text = lossy(&request.project.join(file));
        mentioned.extend(words(&text).map(|word| (word.to_string(), "named in another file")));
    }
    for at in &lost {
        let text = lossy(&units[*at].source.path);
        mentioned.extend(words(&text).map(|word| (word.to_string(), "named by a file that was not read")));
    }
    let hand_backs = lost
        .iter()
        .map(|at| fact_hand_back(&units[*at].relative, Reason::Unparsed, None))
        .collect();
    (declared::link(table, found, &mentioned), hand_backs)
}
