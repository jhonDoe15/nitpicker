//! `list-item-fetch`: a list renders a component for each entry and that component asks for the entry's data itself,
//! so a list of 100 sends 100 requests. The list and the fetch are usually in different files.
mod fetch;
mod find;
mod render;
mod value;
mod walk;

use crate::engine::report::{self, Reason};
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::resolve::{take_unread, with_side_parsed};
use crate::typescript::ParsedFile;
use find::{Callable, Module, default_function, resolve};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::path::Path;
use walk::{Frame, Site, Walk, bind_parameters};

const COMMAND: &str = "list-item-fetch";
const EXTENSIONS: [&str; 2] = ["tsx", "jsx"];

fn considered(relative: &str) -> bool {
    let extension = Path::new(relative).extension().and_then(|extension| extension.to_str());
    let story = relative.contains(".stories.") || relative.contains("__mocks__");
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension)) && !is_test(relative) && !story
}

/// The names of the functions a module declares at its top level.
fn declared_names(parsed: &ParsedFile) -> Vec<String> {
    let semantic = parsed.semantic();
    let scoping = semantic.scoping();
    let own = scoping.iter_bindings_in(scoping.root_scope_id()).filter(|id| !scoping.symbol_flags(*id).is_import());
    let mut names: Vec<String> = own.map(|id| scoping.symbol_name(id).to_string()).collect();
    names.sort();
    names
}

fn component(walk: &mut Walk, module: Module, found: Module, name: &str, callable: Callable) {
    if found.path != module.path {
        return;
    }
    let mut env = std::collections::HashMap::new();
    let props = value::Bound::Record(Default::default(), value::Value::other());
    bind_parameters(&mut env, callable, &[props]);
    let mut frame = Frame::new(found, name, env, false);
    walk.body(&mut frame, callable.body);
}

/// The lists of the file whose rows fetch, or nothing to say when there is too much to read.
fn sites(parsed: &ParsedFile) -> Option<Vec<(u32, String)>> {
    let module = Module::of(parsed);
    if module.batches() {
        return Some(Vec::new());
    }
    let mut walk = Walk::of(module.path);
    for name in declared_names(parsed) {
        resolve(module, &name, &mut |found, callable| component(&mut walk, module, found, &name, callable));
    }
    default_function(module, &mut |found, callable| component(&mut walk, module, found, "default", callable));
    if walk.exhausted {
        return None;
    }
    if walk.batched {
        return Some(Vec::new());
    }
    let mut found: Vec<(u32, String)> = walk.sites.into_iter().map(|site| (site.hit.at, message(&site))).collect();
    found.sort();
    found.dedup_by_key(|(at, _)| *at);
    Some(found)
}

fn message(Site { list, hit }: &Site) -> String {
    let through = if hit.component == hit.row { String::new() } else { format!(" in `{}`", hit.component) };
    format!(
        "`{}` is rendered for each entry of `{list}`, and `{}`{through} fetches with `{}`, so the list sends a request \
         for each entry. Fetch them in one request above the list and pass the results down.",
        hit.row, hit.hook, hit.path,
    )
}

fn read(project: &Path, relative: &str) -> Result<Vec<Value>, Value> {
    let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
    if !crate::context::command::inside(relative) {
        return Err(lost("outside the project"));
    }
    let path = project.join(relative).to_string_lossy().into_owned();
    let Some(text) = crate::engine::source::read_text(Path::new(&path)) else { return Err(lost("cannot read")) };
    if is_generated(&text) || !text.contains(".map(") && !text.contains(".flatMap(") {
        return Ok(Vec::new());
    }
    take_unread();
    let found = crate::engine::guard::file(COMMAND, relative, || {
        with_side_parsed(&path, &text, |parsed| {
            let at = |offset: u32| {
                (parsed.lines.line(offset) as usize, parsed.lines.column_utf16(parsed.text, offset) as usize + 1)
            };
            let found = sites(parsed)?;
            let found = found
                .into_iter()
                .map(|(start, message)| {
                    report::finding(relative, COMMAND, at(start), None, &message, Map::new())
                })
                .collect::<Vec<Value>>();
            Some(found)
        })
    });
    let found = found.and_then(|found| found.ok_or_else(|| "cannot parse".to_string()));
    let found = found.and_then(|found| found.ok_or_else(|| "too many components to read".to_string()));
    let found = found.map_err(|why| lost(&why));
    match take_unread() {
        Some(missing) if found.as_ref().is_ok_and(Vec::is_empty) => Err(lost(&format!("cannot read {missing}"))),
        _ => found,
    }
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
    let mut names: Vec<String> =
        listed.lines().map(|line| line.trim().replace('\\', "/")).filter(|name| considered(name)).collect();
    names.sort();
    names.dedup();
    let read: Vec<_> = names.par_iter().map(|name| read(&project, name)).collect();
    let (mut findings, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(found) => findings.extend(found),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
