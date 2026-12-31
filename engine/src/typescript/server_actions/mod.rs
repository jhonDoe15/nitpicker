//! `server-action-without-auth`: an exported function of a `'use server'` module that changes or deletes a record the
//! caller names, without asking who is signed in, when most of the app's writing actions ask. Every such export is a
//! public endpoint, also when only a protected page calls it.
mod graph;
mod names;
pub(crate) use names::is_id;
pub(crate) mod scan;

use crate::engine::report::{self, Reason};
use crate::stated::facts::{is_generated, is_test, package_of};
use crate::typescript::EXTENSIONS;
use graph::{Action, Graph};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "server-action-without-auth";
/// How many writing actions of the app have to check, at the least.
const MIN_CHECKED: usize = 3;

fn considered(relative: &str) -> bool {
    let extension = Path::new(relative).extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension)) && !is_test(relative)
}

struct Open {
    file: String,
    action: Action,
    place: (usize, usize),
    deletes: bool,
}

/// What the writing actions of an app do.
#[derive(Default)]
struct Found {
    open: Vec<Open>,
    /// How often each check is made.
    checks: HashMap<String, usize>,
    writing: usize,
    hand_backs: Vec<Value>,
}

impl Found {
    /// The check to follow, when most writing actions make one.
    fn usual(&self) -> Option<&str> {
        let checked: usize = self.checks.values().sum();
        let most = self
            .checks
            .iter()
            .max_by(|left, right| left.1.cmp(right.1).then(right.0.cmp(left.0)));
        most.filter(|_| checked >= MIN_CHECKED && checked * 2 > self.writing)
            .map(|(name, _)| name.as_str())
    }
}

fn message(open: &Open, check: &str) -> String {
    let does = if open.deletes { "deletes" } else { "changes" };
    format!(
        "`{}` {does} the record whose id it is given and never asks who is signed in. Every action that the \
         browser can call is a public endpoint, even when only a protected page calls it, so anyone can send it \
         any id. Check first, as most actions here do (`{check}`), and check that the user may change this record.",
        open.action.name
    )
}

fn action(graph: &mut Graph, relative: &str, action: Action, found: &mut Found) {
    let reach = graph.reach(&action.file, &action.local);
    if !reach.writes {
        return;
    }
    if let Some(check) = reach.check {
        found.writing += 1;
        *found.checks.entry(check).or_default() += 1;
        return;
    }
    let Some(module) = graph.module(&action.file) else {
        return;
    };
    let piece = &module.pieces[&action.local];
    let mut own = piece.writes.iter().filter(|write| {
        write
            .client
            .as_ref()
            .is_none_or(|client| graph.is_privileged(&action.file, client))
    });
    let picked = own.find(|write| write.picked);
    let acts_as_user = picked.is_none() && own.next().is_none() && !piece.writes.is_empty();
    if reach.hint || acts_as_user {
        return;
    }
    found.writing += 1;
    if let Some(write) = picked.filter(|_| !names::is_open(&action.name)) {
        let (place, deletes) = (piece.place, write.deletes);
        found.open.push(Open {
            file: relative.to_string(),
            action,
            place,
            deletes,
        });
    }
}

/// Whether the module is part of the browser code, or renders it and hands it functions.
fn is_view(file: &str, text: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let is_hook = name.starts_with("use-")
        || name
            .strip_prefix("use")
            .is_some_and(|rest| rest.starts_with(char::is_uppercase));
    let signs = ["'react'", "\"react\"", "react-query", "'swr'", "\"swr\"", "use client"];
    is_hook || file.ends_with(".tsx") || file.ends_with(".jsx") || signs.iter().any(|sign| text.contains(sign))
}

/// What components and hooks import. Next.js gives only those actions an address.
fn exposed(graph: &mut Graph, project: &Path, names: &[String]) -> HashSet<(PathBuf, String)> {
    let views: Vec<PathBuf> = names
        .par_iter()
        .filter_map(|name| {
            let file = project.join(name);
            let text = crate::engine::source::read_text(&file)?;
            is_view(name, &text).then_some(file)
        })
        .collect();
    let mut found = HashSet::new();
    for file in views {
        found.extend(graph.imports(&file).into_iter().filter(|(target, _)| *target != file));
    }
    found
}

fn check(project: &Path, files: &[String], names: &[String]) -> (Vec<Value>, Vec<Value>) {
    let (mut graph, mut found) = (Graph::default(), Found::default());
    for relative in files {
        let file = project.join(relative);
        if graph.module(&file).is_none() {
            found
                .hand_backs
                .push(report::fact_hand_back(relative, Reason::Unparsed, Some("cannot parse")));
        }
        for each in graph.actions(&file) {
            action(&mut graph, relative, each, &mut found);
        }
    }
    let Some(check) = found.usual().map(str::to_string) else {
        return (Vec::new(), found.hand_backs);
    };
    if found.open.is_empty() {
        return (Vec::new(), found.hand_backs);
    }
    let exposed = exposed(&mut graph, project, names);
    let is_exposed = |open: &&Open| exposed.contains(&(open.action.file.clone(), open.action.local.clone()));
    let findings = found.open.iter().filter(is_exposed).map(|open| {
        let mut data = Map::new();
        data.insert("subject".to_string(), json!(open.action.name));
        report::finding(&open.file, COMMAND, open.place, None, &message(open, &check), data)
    });
    (findings.collect(), found.hand_backs)
}

/// The files with server actions, by the package they belong to.
fn apps(project: &Path, names: &[String]) -> Vec<Vec<String>> {
    let with_actions: Vec<String> = names
        .par_iter()
        .filter(|name| {
            let text = crate::engine::source::read_text(&project.join(name)).unwrap_or_default();
            text.contains("use server") && !is_generated(&text)
        })
        .cloned()
        .collect();
    let mut apps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in with_actions {
        apps.entry(package_of(project, &name)).or_default().push(name);
    }
    apps.into_values().collect()
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(COMMAND, args);
    let (mut out, mut project, mut files) = (None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let project = std::path::absolute(&project).unwrap_or_else(|_| project.clone().into());
    let listed = crate::cli::args::read(&list);
    let mut names: Vec<String> = listed
        .lines()
        .map(|line| line.trim().replace('\\', "/"))
        .filter(|name| considered(name) && crate::context::command::inside(name))
        .collect();
    names.sort();
    names.dedup();
    let checked: Vec<_> = apps(&project, &names)
        .par_iter()
        .map(|files| check(&project, files, &names))
        .collect();
    let (mut findings, mut hand_backs) = (Vec::new(), Vec::new());
    for (found, lost) in checked {
        findings.extend(found);
        hand_backs.extend(lost);
    }
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
