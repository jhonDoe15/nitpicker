//! `skipped-request-validation`: class-validator rules on a NestJS request class that never run. The pipe goes into a
//! nested object only through `@ValidateNested`, builds its class only through `@Type`, skips a list bound straight to
//! a parameter, and does nothing where the application never registers it.
mod decorators;
mod facts;
mod lookup;
mod report;
mod settings;

use crate::cli::typescript::{ListedProject, shown};
use crate::engine::report::{self as answer, Reason};
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::nest;
use crate::typescript::nest::names::Source;
use crate::typescript::resolve::{take_unread, with_side_parsed};
use facts::FileFacts;
use rayon::prelude::*;
use report::{File, Findings};
use serde_json::{Map, Value, json};
use settings::Signs;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "skipped-request-validation";
/// Handlers and request classes need written types, which JavaScript has not.
const TYPED: [&str; 3] = ["ts", "mts", "cts"];
const UNTYPED: [&str; 3] = ["js", "mjs", "cjs"];

fn extension(relative: &str) -> &str {
    Path::new(relative)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
}

fn considered(relative: &str) -> bool {
    let known = TYPED.contains(&extension(relative)) || UNTYPED.contains(&extension(relative));
    let support = [".d.ts", ".e2e-", ".stories."]
        .iter()
        .any(|sign| relative.contains(sign))
        || relative.split('/').any(|folder| folder == "e2e");
    known && !is_test(relative) && !support && crate::context::command::inside(relative)
}

fn is_example(relative: &str) -> bool {
    relative
        .split('/')
        .any(|folder| matches!(folder, "example" | "examples"))
}

/// The calls that create an application or connect a microservice to it, and whether the file serves one. `None`
/// when a file that may have them cannot be parsed, such as a template that a code generator fills in.
fn calls(file: &Path, text: &str) -> Option<(nest::applications::Calls, bool)> {
    if !text.contains("NestFactory") && !text.contains("connectMicroservice") {
        return Some(Default::default());
    }
    let read = with_side_parsed(&file.to_string_lossy(), text, |parsed| {
        let is_handler = nest::names::Links::of(parsed).exports.contains_key("handler");
        (nest::applications::calls(parsed), is_handler)
    });
    let (calls, is_handler) = read?;
    let serves = is_handler
        || [".listen(", "startAllMicroservices"]
            .iter()
            .any(|sign| text.contains(sign));
    Some((calls, serves))
}

/// What one listed file adds: what it says about the application, and the handlers it declares.
fn read(file: &Path, relative: &str) -> Result<(File, Option<FileFacts>), String> {
    let text = crate::engine::source::read_text(file).ok_or("cannot read")?;
    let mut found = File {
        signs: Signs::default(),
        calls: Default::default(),
        serves: false,
    };
    if is_generated(&text) || !TYPED.contains(&extension(relative)) || is_example(relative) {
        return Ok((found, None));
    }
    match calls(file, &text) {
        Some((calls, serves)) => (found.calls, found.serves) = (calls, serves),
        None => found.signs.has_unread_calls = true,
    }
    if !facts::may_bind(&text) {
        return Ok((found, None));
    }
    let facts = FileFacts::read(file, &text).ok_or("cannot parse")?;
    Ok((found, Some(facts)))
}

fn row(file: &str, why: &str) -> Value {
    answer::fact_hand_back(file, Reason::Unparsed, Some(why))
}

/// What the text of each file says about validation.
fn add_signs(files: &mut BTreeMap<PathBuf, File>) {
    files.par_iter_mut().for_each(|(path, file)| {
        let text = crate::engine::source::read_text(path).filter(|text| !is_generated(text));
        if let Some(text) = text {
            file.signs.add(&Signs::of(&text, path));
        }
    });
}

/// The findings and the files that were needed and could not be read.
fn checked(project: &Path, names: &[String]) -> (Findings, Vec<Value>) {
    let answers: Vec<_> = names
        .par_iter()
        .map(|name| crate::engine::guard::file(COMMAND, name, || read(&project.join(name), name)).and_then(|it| it))
        .collect();
    let mut files = BTreeMap::new();
    let (mut all, mut bound, mut hand_backs) = (Signs::default(), Vec::new(), Vec::new());
    for (name, answer) in names.iter().zip(answers) {
        match answer {
            Ok((found, facts)) => {
                files.insert(project.join(name), found);
                bound.extend(facts);
            }
            Err(why) => hand_backs.push(row(name, &why)),
        }
    }
    if !hand_backs.is_empty() {
        return (Findings::new(), hand_backs);
    }
    // Nothing is asked of a project without handlers, and most projects have none.
    if !bound.is_empty() {
        add_signs(&mut files);
        files.values().for_each(|file| all.add(&file.signs));
    }
    take_unread();
    let listed: HashSet<PathBuf> = files.keys().cloned().collect();
    let lookup = lookup::Lookup::new(bound);
    let (applications, mut lost) = report::applications(&files);
    let findings = report::findings(&lookup, &applications, &all, &listed, project);
    lost.extend(lookup.unread());
    lost.extend(take_unread().map(PathBuf::from));
    (
        findings,
        lost.iter()
            .map(|file| row(&shown(file, project), "cannot read or parse"))
            .collect(),
    )
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, considered);
    let (found, hand_backs) = checked(&project, &names);
    let findings: Vec<Value> = found
        .into_iter()
        .map(|((file, place), said)| (shown(&file, &project), place, said))
        .filter(|(file, _, _)| names.binary_search(file).is_ok())
        .map(|(file, place, said)| {
            let data = Map::from_iter([("subject".to_string(), json!(said.subject))]);
            answer::finding(&file, COMMAND, place, None, &said.message, data)
        })
        .collect();
    let output = answer::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
