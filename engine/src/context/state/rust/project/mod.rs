mod across;
mod index;
mod modules;
mod touched;

use super::owners::{self, Found, Reach, Target};
use super::structs;
use crate::context::state::facts::Declared;
use crate::engine::report::{self, Reason};
use crate::engine::source::{ParentTable, SourceFile};
use index::Index;
use modules::Modules;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

pub struct Request<'a> {
    pub project: &'a Path,
    pub files: Vec<String>,
    pub published: Vec<String>,
    pub other: Vec<String>,
}

struct Listed {
    name: String,
    file: SourceFile,
}

struct Candidate {
    at: usize,
    owner: String,
    fields: Vec<(String, bool)>,
    below: HashSet<usize>,
    matched: bool,
}

struct Whole {
    files: Vec<Listed>,
    index: Index,
    candidates: Vec<Candidate>,
    unread: HashSet<String>,
    modules: Modules,
    lost: HashSet<usize>,
    published: HashSet<String>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
}

fn candidates(files: &[Listed], index: &Index, modules: &Modules) -> Vec<Candidate> {
    let mut found = Vec::new();
    for (at, listed) in files.iter().enumerate() {
        let root = listed.file.tree.root_node();
        let _parents = ParentTable::of(root);
        for item in structs(&listed.file, root) {
            let owner = owners::name(&listed.file, item);
            let fields = owners::names(&listed.file, item);
            let matched = !index.ambiguous.contains(&owner);
            found.push(Candidate {
                at,
                owner,
                fields,
                below: modules.below(at).0,
                matched,
            });
        }
    }
    found
}

impl Whole {
    fn closed_below(&self, at: usize, matched: bool) -> bool {
        if !matched {
            let listed = &self.files[at];
            let root = listed.file.tree.root_node();
            let _parents = ParentTable::of(root);
            return owners::outside_modules(&listed.file, root).is_empty();
        }
        let (below, complete) = self.modules.below(at);
        complete && !below.iter().any(|it| self.lost.contains(it))
    }

    fn owners(&self, at: usize, outside: Vec<Found>) -> Vec<Declared> {
        let listed = &self.files[at];
        let file = &listed.file;
        let root = file.tree.root_node();
        let _parents = ParentTable::of(root);
        let code = owners::code(file, root);
        let published = self.published.contains(&listed.name);
        let structs = structs(file, root);
        let mut types = self.index.types.clone();
        for item in &structs {
            let owner = owners::name(file, *item);
            if self.index.ambiguous.contains(&owner) {
                types.insert(owner, owners::declared_types(file, *item));
            }
        }
        let mut declared = Vec::new();
        for (item, extra) in structs.into_iter().zip(outside) {
            let owner = owners::name(file, item);
            let matched = !self.index.ambiguous.contains(&owner);
            let kept = |field: &str| !matched || published || self.unread.contains(field);
            let reach = Reach {
                kept: &kept,
                children_outside: !self.closed_below(at, matched),
            };
            let names = owners::names(file, item).into_iter().map(|(name, _)| name).collect();
            let target = Target {
                owner: &owner,
                fields: names,
                types: &types,
                foreign: false,
            };
            let mut found = owners::visit(file, target, &code);
            found.join(extra);
            declared.extend(owners::declared(file, item, &reach, found));
        }
        declared
    }

    fn outside(&mut self, pass: &'static str) -> (Vec<Vec<Found>>, Vec<Value>) {
        let visited: Vec<Result<Vec<(usize, Found)>, String>> = self
            .files
            .par_iter()
            .enumerate()
            .map(|(at, listed)| {
                crate::engine::guard::file(pass, &listed.name, || {
                    across::visits(at, listed, &self.candidates, &self.index.types)
                })
            })
            .collect();
        let mut joined: Vec<Found> = self.candidates.iter().map(|_| Found::default()).collect();
        let mut hand_backs = Vec::new();
        for (at, (listed, result)) in self.files.iter().zip(visited).enumerate() {
            match result {
                Ok(found) => found.into_iter().for_each(|(id, found)| joined[id].join(found)),
                Err(reason) => {
                    hand_backs.push(report::fact_hand_back(&listed.name, Reason::Unparsed, Some(&reason)));
                    self.lost.insert(at);
                    self.unread.extend(words(&listed.file.text).map(str::to_string));
                }
            }
        }
        let mut grouped: Vec<Vec<Found>> = self.files.iter().map(|_| Vec::new()).collect();
        for (candidate, found) in self.candidates.iter().zip(joined) {
            grouped[candidate.at].push(found);
        }
        (grouped, hand_backs)
    }
}

type Lowered = (Vec<(String, Vec<Declared>)>, Vec<Value>);

pub fn read(
    request: &Request,
    parse: impl Fn(&str) -> Result<SourceFile, Value> + Sync,
    pass: &'static str,
) -> Lowered {
    let parsed: Vec<(String, Result<SourceFile, Value>)> = request
        .files
        .par_iter()
        .map(|name| (name.clone(), parse(name)))
        .collect();
    let (mut files, mut broken, mut hand_backs) = (Vec::new(), Vec::new(), Vec::new());
    for (name, result) in parsed {
        match result {
            Ok(file) => files.push(Listed { name, file }),
            Err(hand_back) => {
                broken.push(name);
                hand_backs.push(hand_back);
            }
        }
    }
    let mut unread = HashSet::new();
    for relative in request.other.iter().chain(&broken) {
        let path = request.project.join(relative).to_string_lossy().into_owned();
        let text = String::from_utf8_lossy(&crate::cli::args::read_bytes(&path)).into_owned();
        unread.extend(words(&text).map(str::to_string));
    }
    let index = index::of(files.iter().map(|listed| &listed.file));
    let published = request.published.iter().cloned().collect();
    let modules = Modules::of(&files);
    let candidates = candidates(&files, &index, &modules);
    let mut whole = Whole {
        files,
        index,
        candidates,
        unread,
        modules,
        lost: HashSet::new(),
        published,
    };
    let (outside, failed) = whole.outside(pass);
    hand_backs.extend(failed);
    let states: Vec<Result<(String, Vec<Declared>), Value>> = outside
        .into_par_iter()
        .enumerate()
        .map(|(at, outside)| {
            let name = &whole.files[at].name;
            let owners = crate::engine::guard::file(pass, name, || whole.owners(at, outside));
            let lost = |reason: String| report::fact_hand_back(name, Reason::Unparsed, Some(&reason));
            owners.map(|owners| (name.clone(), owners)).map_err(lost)
        })
        .collect();
    let mut found = Vec::new();
    for state in states {
        match state {
            Ok(state) => found.push(state),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    (found, hand_backs)
}
