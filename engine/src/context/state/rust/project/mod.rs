mod index;

use super::owners::{self, Found, Reach, Target};
use super::structs;
use crate::context::state::facts::Declared;
use crate::engine::report::{self, Reason};
use crate::engine::source::{ParentTable, SourceFile};
use index::Index;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tree_sitter::Node;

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

struct Whole {
    files: Vec<Listed>,
    index: Index,
    unread: HashSet<String>,
    published: HashSet<String>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
}

fn module(name: &str) -> String {
    let (folder, last) = name.rsplit_once('/').map_or(("", name), |(folder, last)| (folder, last));
    let stem = last.strip_suffix(".rs").unwrap_or(last);
    let own = if matches!(stem, "mod" | "lib" | "main") { "" } else { stem };
    [folder, own].iter().filter(|it| !it.is_empty()).map(|it| format!("{it}/")).collect()
}

impl Whole {
    fn resolved(&self, listed: &Listed, root: Node) -> bool {
        let folder = module(&listed.name);
        let known = |path: String| self.files.iter().any(|it| it.name == path);
        owners::outside_modules(&listed.file, root).into_iter().all(|item| {
            let name = owners::name(&listed.file, item);
            let moved = item.prev_named_sibling().is_some_and(|it| listed.file.text[it.byte_range()].contains("path"));
            !moved && (known(format!("{folder}{name}.rs")) || known(format!("{folder}{name}/mod.rs")))
        })
    }

    fn elsewhere(&self, at: usize, owner: &str, fields: &[(String, bool)], found: &mut Found) {
        let folder = module(&self.files[at].name);
        for (other, listed) in self.files.iter().enumerate().filter(|(other, _)| *other != at) {
            let descendant = listed.name.starts_with(&folder);
            let reached = fields.iter().filter(|(_, shown)| *shown || descendant).map(|(name, _)| name.clone());
            let reached: Vec<String> = reached.collect();
            let text = &listed.file.text;
            if reached.is_empty() || !(text.contains(owner) || reached.iter().any(|it| text.contains(it))) {
                continue;
            }
            let root = listed.file.tree.root_node();
            let _parents = ParentTable::of(root);
            let target = Target { owner, fields: reached, types: &self.index.types };
            let seen = owners::visit(&listed.file, target, &owners::functions(&listed.file, root));
            for mut body in seen.bodies.into_iter().filter(|body| crate::context::state::facts::writes(&body.steps)) {
                body.file = Some(listed.name.clone());
                found.bodies.push(body);
            }
            found.written.extend(seen.written);
            found.shared.extend(seen.shared);
            for (field, reason) in seen.opened {
                found.opened.entry(field).or_insert(reason);
            }
        }
    }

    fn owners(&self, at: usize) -> Vec<Declared> {
        let listed = &self.files[at];
        let file = &listed.file;
        let root = file.tree.root_node();
        let _parents = ParentTable::of(root);
        let functions = owners::functions(file, root);
        let resolved = self.resolved(listed, root);
        let published = self.published.contains(&listed.name);
        let mut declared = Vec::new();
        for item in structs(file, root) {
            let owner = owners::name(file, item);
            let fields = owners::names(file, item);
            let matched = !self.index.ambiguous.contains(&owner);
            let kept = |field: &str| !matched || published || self.unread.contains(field);
            let reach = Reach { kept: &kept, children_outside: !resolved };
            let names = fields.iter().map(|(name, _)| name.clone()).collect();
            let mut types = HashMap::new();
            if !matched {
                types = self.index.types.clone();
                types.insert(owner.clone(), owners::declared_types(file, item));
            }
            let types = if matched { &self.index.types } else { &types };
            let target = Target { owner: &owner, fields: names, types };
            let mut found = owners::visit(file, target, &functions);
            if matched {
                self.elsewhere(at, &owner, &fields, &mut found);
            }
            declared.extend(owners::declared(file, item, &reach, found));
        }
        declared
    }
}

type Lowered = (Vec<(String, Vec<Declared>)>, Vec<Value>);

pub fn read(
    request: &Request,
    parse: impl Fn(&str) -> Result<SourceFile, Value> + Sync,
    pass: &'static str,
) -> Lowered {
    let parsed: Vec<(String, Result<SourceFile, Value>)> =
        request.files.par_iter().map(|name| (name.clone(), parse(name))).collect();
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
    let whole = Whole { files, index, unread, published };
    let states: Vec<Result<(String, Vec<Declared>), Value>> = (0..whole.files.len())
        .into_par_iter()
        .map(|at| {
            let name = &whole.files[at].name;
            let owners = crate::engine::guard::file(pass, name, || whole.owners(at));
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
