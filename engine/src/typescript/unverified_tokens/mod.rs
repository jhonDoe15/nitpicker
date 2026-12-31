//! `unverified-token-trusted`: a token from the caller that is only decoded, never verified, and then says who the
//! caller is or what they may do.
mod entries;
mod judge;
mod report;
mod run;

use crate::cli::typescript::ListedProject;
use crate::engine::report::{self as facts, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::has_extension;
use crate::typescript::value_flow::{Project, with_project};
use serde_json::{Value, json};
use std::path::Path;

const COMMAND: &str = "unverified-token-trusted";

fn may_decode(text: &str) -> bool {
    ["ecode", "split('.')", "split(\".\")"]
        .iter()
        .any(|word| text.contains(word))
}

fn check<'a>(project: &mut Project<'a>, root: &Path, names: &[String]) -> (Vec<Value>, Vec<Value>) {
    let mut hand_backs = Vec::new();
    let mut listed = Vec::new();
    for name in names {
        match project.load(&root.join(name)) {
            Some(module) => listed.push((module, name.as_str())),
            None => hand_backs.push(facts::fact_hand_back(name, Reason::Unparsed, Some("cannot parse"))),
        }
    }
    let chains = entries::chains(project, &listed);
    let found = run::chains(project, &chains);
    (report::findings(project, &listed, found), hand_backs)
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, |name| {
        has_extension(name, EXTENSIONS) && !is_test(name) && crate::context::command::inside(name)
    });
    let decodes = names.iter().any(|name| {
        let text = read_text(&project.join(name)).unwrap_or_default();
        !is_generated(&text) && may_decode(&text)
    });
    let (findings, hand_backs) = match decodes {
        true => with_project(|loaded| check(loaded, &project, &names)),
        false => (Vec::new(), Vec::new()),
    };
    let output = facts::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
