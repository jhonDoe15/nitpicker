//! `skipped-request-validation`: class-validator rules on a NestJS request class that never run. The pipe goes into a
//! nested object only through `@ValidateNested`, builds its class only through `@Type`, skips a list bound straight to
//! a parameter, and does nothing where the application never registers it.
mod check;
mod decorators;
pub mod facts;
mod lookup;
mod signs;

use crate::cli::typescript::{ListedProject, shown};
use crate::engine::report::{self, Reason};
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::resolve::take_unread;
use facts::FileFacts;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use signs::Signs;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "skipped-request-validation";
/// Handlers and request classes need written types, which JavaScript has not.
const TYPED: [&str; 3] = ["ts", "mts", "cts"];
const UNTYPED: [&str; 3] = ["js", "mjs", "cjs"];

/// Where a finding stands and what it says.
type Findings = BTreeMap<(PathBuf, (usize, usize)), String>;

fn extension(relative: &str) -> &str {
    Path::new(relative).extension().and_then(|extension| extension.to_str()).unwrap_or_default()
}

fn considered(relative: &str) -> bool {
    let known = TYPED.contains(&extension(relative)) || UNTYPED.contains(&extension(relative));
    let support = [".d.ts", ".e2e-", ".stories."].iter().any(|sign| relative.contains(sign))
        || relative.split('/').any(|folder| folder == "e2e");
    known && !is_test(relative) && !support && crate::context::command::inside(relative)
}

fn is_example(relative: &str) -> bool {
    relative.split('/').any(|folder| matches!(folder, "example" | "examples"))
}

/// What one listed file adds: what the whole application says about validation, and the handlers it declares.
fn read(file: &Path, relative: &str) -> Result<(Signs, Option<FileFacts>), String> {
    let text = crate::engine::source::read_text(file).ok_or("cannot read")?;
    if is_generated(&text) {
        return Ok((Signs::default(), None));
    }
    let signs = Signs::of(&text, file);
    if !TYPED.contains(&extension(relative)) || is_example(relative) || !facts::may_bind(&text) {
        return Ok((signs, None));
    }
    let facts = FileFacts::read(file, &text).ok_or("cannot parse")?;
    Ok((signs, Some(facts)))
}

fn row(file: &str, why: &str) -> Value {
    report::fact_hand_back(file, Reason::Unparsed, Some(why))
}

/// The findings and the files that were needed and could not be read.
fn checked(project: &Path, names: &[String]) -> (Findings, Vec<Value>) {
    let answers: Vec<_> = names
        .par_iter()
        .map(|name| crate::engine::guard::file(COMMAND, name, || read(&project.join(name), name)).and_then(|it| it))
        .collect();
    let mut signs = Signs::default();
    let (mut bound, mut hand_backs) = (Vec::new(), Vec::new());
    for (name, answer) in names.iter().zip(answers) {
        match answer {
            Ok((found, facts)) => {
                signs.add(found);
                bound.extend(facts);
            }
            Err(why) => hand_backs.push(row(name, &why)),
        }
    }
    if !hand_backs.is_empty() {
        return (Findings::new(), hand_backs);
    }
    take_unread();
    let listed: HashSet<PathBuf> = names.iter().map(|name| project.join(name)).collect();
    let lookup = lookup::Lookup::new(bound);
    let findings = check::findings(&lookup, &signs, &listed);
    let mut lost = lookup.unread();
    lost.extend(take_unread().map(PathBuf::from));
    (findings, lost.iter().map(|file| row(&shown(file, project), "cannot read or parse")).collect())
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, considered);
    let (found, hand_backs) = checked(&project, &names);
    let findings: Vec<Value> = found
        .into_iter()
        .map(|((file, place), message)| (shown(&file, &project), place, message))
        .filter(|(file, _, _)| names.binary_search(file).is_ok())
        .map(|(file, place, message)| report::finding(&file, COMMAND, place, None, &message, Map::new()))
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
