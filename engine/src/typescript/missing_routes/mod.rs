mod address;
mod code;
mod elsewhere;
mod project;
mod report;
mod requests;
mod routes;

use crate::cli::typescript::{ListedProject, shown};
use crate::engine::report::{self as output, Reason};
use crate::stated::facts::is_generated;
use crate::stated::settings::is_test_or_story;
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::has_extension;
use code::{At, Env, Module, Modules};
use rayon::prelude::*;
use report::{App, Others, Wrong, judge};
use requests::{Client, Helpers, Reader, client_of};
use routes::{Disk, may_be_in_app};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

pub const COMMAND: &str = "request-without-route";
const ONLY_TESTS: [&str; 4] = ["e2e", "cypress", "playwright", ".storybook"];
const TEST_SETUP: [&str; 2] = ["jest.", "vitest."];

type Findings = BTreeMap<(String, (usize, usize), String), String>;

fn considered(relative: &str) -> bool {
    let is_support = relative.split('/').any(|folder| ONLY_TESTS.contains(&folder));
    let name = relative.rsplit('/').next().unwrap_or(relative);
    let is_setup = TEST_SETUP.iter().any(|stem| name.starts_with(stem));
    let is_test_code = is_support || is_setup || is_test_or_story(relative);
    has_extension(relative, EXTENSIONS) && !is_test_code
}

fn read(project: &std::path::Path, names: &[String]) -> Listed {
    let read: Vec<_> = names
        .par_iter()
        .map(|name| {
            let path = project.join(name);
            let lost = |why: &str| Err(output::fact_hand_back(name, Reason::Unparsed, Some(why)));
            if !crate::context::command::inside(name) {
                return lost("outside the project");
            }
            let Some(text) = crate::engine::source::read_text(&path) else {
                return lost("cannot read");
            };
            if is_generated(&text) {
                return Ok(None);
            }
            match crate::engine::guard::file(COMMAND, name, || code::lower(&path)) {
                Ok(Some(module)) => Ok(Some((name.clone(), module))),
                Ok(None) => lost("cannot parse"),
                Err(why) => lost(&why),
            }
        })
        .collect();
    let (mut modules, mut lost) = (Vec::new(), Vec::new());
    for each in read {
        match each {
            Ok(module) => modules.extend(module),
            Err(hand_back) => lost.push(hand_back),
        }
    }
    (modules, lost)
}

fn add(findings: &mut Findings, file: &str, place: (usize, usize), wrong: Vec<Wrong>) {
    for each in wrong {
        findings
            .entry((file.to_string(), place, each.subject))
            .or_insert(each.message);
    }
}

fn helper(modules: &Modules, module: &Rc<Module>, call: &code::Call) -> Option<(Rc<Module>, usize, Vec<code::Expr>)> {
    match client_of(modules, module, call, None) {
        Client::Function(of, function) => Some((of, function, call.args.clone())),
        Client::Swr => {
            let fetcher = modules.resolve(&At::new(module, call.args.get(1)?), None);
            let code::Expr::Function(function) = fetcher.value else {
                return None;
            };
            Some((fetcher.module, function, vec![call.args[0].clone()]))
        }
        _ => None,
    }
}

fn check(reader: &Reader, app: &App, others: &Others, files: &[(String, Rc<Module>)], findings: &mut Findings) {
    let mut reported: HashSet<(PathBuf, usize)> = HashSet::new();
    for (name, module) in files {
        for (at, call) in module.calls.iter().enumerate() {
            let wrong = reader
                .request(module, call, None)
                .map(|request| judge(app, others, &request));
            if let Some(wrong) = wrong.filter(|wrong| !wrong.is_empty()) {
                reported.insert((module.path.clone(), at));
                add(findings, name, call.place, wrong);
            }
        }
    }
    let mut helpers = Helpers::default();
    for (name, module) in files {
        for call in &module.calls {
            let Some((of, function, args)) = helper(reader.modules, module, call) else {
                continue;
            };
            let Some(inner) = helpers.inner(reader, &of, function) else {
                continue;
            };
            let is_known = of.calls.iter().position(|each| std::ptr::eq(each, inner));
            if is_known.is_some_and(|at| reported.contains(&(of.path.clone(), at))) {
                continue;
            }
            let env = Env {
                path: of.path.clone(),
                function,
                args,
                caller: module.clone(),
            };
            if let Some(request) = reader.request(&of, inner, Some(&env)) {
                add(findings, name, call.place, judge(app, others, &request));
            }
        }
    }
}

type Listed = (Vec<(String, Module)>, Vec<Value>);

fn written(out: &str, hand_backs: Vec<Value>, findings: Vec<Value>) {
    let report = output::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(out, &format!("{}\n", serde_json::to_string(&report).expect("json")));
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, considered);
    let outside_apps = (!may_be_in_app(&project, &names)).then(|| read(&project, &names));
    if outside_apps.as_ref().is_some_and(|(_, lost)| lost.is_empty()) {
        written(&out, Vec::new(), Vec::new());
        return;
    }
    let disk = Disk::of(&project);
    let has_app = disk.packages.iter().any(|package| disk.is_app(package));
    let (read, hand_backs): Listed = match has_app {
        true => outside_apps.unwrap_or_else(|| read(&project, &names)),
        false => (Vec::new(), Vec::new()),
    };
    let findings = judged(&project, disk, read);
    written(&out, hand_backs, findings);
}

fn judged(project: &std::path::Path, disk: Disk, read: Vec<(String, Module)>) -> Vec<Value> {
    let mut findings = Findings::new();
    let modules = Modules::default();
    let files: Vec<(String, Rc<Module>)> = read
        .into_iter()
        .map(|(name, module)| (name, modules.add(module)))
        .collect();
    let repository = project::read(&modules, disk, &files);
    for (at, app) in repository.apps.iter().enumerate() {
        if !app.can_be_judged {
            continue;
        }
        let app = &app.routes;
        let own = repository.files_of(&app.folder, &files);
        let reached = project::reached(&modules, &own);
        if requests::replaces_fetch(&reached) {
            continue;
        }
        let reader = Reader::new(&modules, &reached);
        check(&reader, app, &repository.others(at), &own, &mut findings);
    }
    findings
        .into_iter()
        .map(|((file, place, subject), message)| {
            let data = Map::from_iter([("subject".to_string(), json!(subject))]);
            output::finding(
                &shown(&project.join(&file), project),
                COMMAND,
                place,
                None,
                &message,
                data,
            )
        })
        .collect()
}
