//! `query-outside-transaction`: a query inside a transaction that runs on another connection.
mod chain;
mod handles;
mod openers;
mod query;
mod report;
mod settings;
mod things;
mod walk;

use crate::cli::typescript::ListedProject;
use crate::engine::report::{self as engine_report, Reason};
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::EXTENSIONS;
use crate::typescript::support::each_file::has_extension;
use crate::typescript::value_flow::{Project, with_project};
use serde_json::{Value, json};
use std::path::Path;

const COMMAND: &str = "query-outside-transaction";

fn check(loaded: &mut Project, project: &Path, names: &[String]) -> (Vec<Value>, Vec<Value>) {
    let texts: Vec<(&String, String)> = names
        .iter()
        .filter_map(|name| Some((name, crate::engine::source::read_text(&project.join(name))?)))
        .collect();
    let skipped = |name: &str, text: &str| is_test(name) || is_generated(text);
    let sources = texts.iter().filter(|(name, text)| !skipped(name, text));
    let settings = settings::read(sources.map(|(_, text)| text.as_str()));
    let mut world = things::World::new(loaded, project, settings);
    let (mut findings, mut hand_backs) = (report::Findings::default(), Vec::new());
    for (name, text) in &texts {
        if skipped(name, text) || !text.contains("ransaction") {
            continue;
        }
        match world.project.load(&project.join(name)) {
            Some(module) => openers::check(&mut world, (module, name), &mut findings),
            None => hand_backs.push(engine_report::fact_hand_back(
                name,
                Reason::Unparsed,
                Some("cannot parse"),
            )),
        }
    }
    (findings.rows(COMMAND), hand_backs)
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } =
        ListedProject::read(COMMAND, args, |name| has_extension(name, EXTENSIONS));
    let project = std::path::absolute(&project).unwrap_or(project);
    let (findings, hand_backs) = with_project(|loaded| check(loaded, &project, &names));
    let output = engine_report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
