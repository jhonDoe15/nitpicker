//! `row-change-without-effect`: a change to a Mongoose document or a Sequelize instance that the library drops. Such a
//! row is a wrapper that keeps the data inside, so `delete` finds nothing to remove, and a value under a name that the
//! model does not have is neither sent nor saved.
mod flow;
mod judge;
mod models;
mod project;
mod values;

use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::EXTENSIONS;
use crate::typescript::resolve::side_parsed_in;
use crate::typescript::support::each_file::has_extension;
use flow::Flow;
use judge::Judge;
use oxc_allocator::Allocator;
use project::{File, Project};
use rayon::prelude::*;
use serde_json::json;

const COMMAND: &str = "row-change-without-effect";
/// A project whose files never name one of these has no such rows.
const LIBRARIES: [&str; 3] = ["mongoose", "sequelize", "typegoose"];

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, |name| {
        has_extension(name, EXTENSIONS) && !is_test(name) && crate::context::command::inside(name)
    });
    let texts: Vec<(&String, Option<String>)> = names
        .par_iter()
        .map(|name| (name, read_text(&project.join(name))))
        .collect();
    let concerned = texts.iter().any(|(_, text)| {
        text.as_ref()
            .is_some_and(|text| LIBRARIES.iter().any(|library| text.contains(library)))
    });
    let mut hand_backs = Vec::new();
    let mut read = Vec::new();
    for (name, text) in texts.into_iter().filter(|_| concerned) {
        match text {
            Some(text) if is_generated(&text) => {}
            Some(text) => read.push((name.clone(), project.join(name).to_string_lossy().into_owned(), text)),
            None => hand_backs.push(report::fact_hand_back(name, Reason::Unparsed, Some("cannot read"))),
        }
    }
    let allocators: Vec<Allocator> = read.iter().map(|_| Allocator::default()).collect();
    let mut parsed = Vec::new();
    for ((name, path, text), allocator) in read.iter().zip(&allocators) {
        match side_parsed_in(allocator, path, text) {
            Some(file) => parsed.push((name, path, file)),
            None => hand_backs.push(report::fact_hand_back(name, Reason::Unparsed, Some("cannot parse"))),
        }
    }
    let files = parsed
        .iter()
        .map(|(name, path, file)| File::new((*name).clone(), path.into(), file))
        .collect();
    let findings = found(&Project::new(files));
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}

fn found(project: &Project) -> Vec<serde_json::Value> {
    let mut flow = Flow::new(project);
    flow.build_models();
    flow.forget();
    if flow.world.models.is_empty() {
        return Vec::new();
    }
    let mut judge = Judge::new(&mut flow);
    (0..project.files.len()).flat_map(|file| judge.findings(file)).collect()
}
