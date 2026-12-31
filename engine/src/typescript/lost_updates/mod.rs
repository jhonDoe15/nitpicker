//! `lost-update`: a stored number that is read, changed in the code and written back, so that one of two
//! requests at the same moment loses its change.
mod eval;
mod ir;
mod judge;
mod libraries;
mod names;
mod project;
mod roots;
mod value;

use crate::engine::report::{self, Reason};
use crate::typescript::EXTENSIONS;
use serde_json::{Map, Value, json};

const COMMAND: &str = "lost-update";

pub fn run(args: &[String]) {
    let crate::cli::typescript::ListedProject { out, project, names } =
        crate::cli::typescript::ListedProject::read(COMMAND, args, |name| {
            crate::typescript::support::each_file::has_extension(name, EXTENSIONS)
        });
    let project = std::path::absolute(&project).unwrap_or(project);
    let (project, lost) = project::Project::read(&project, &names);
    let hand_backs = lost
        .iter()
        .map(|name| report::fact_hand_back(name, Reason::Unparsed, Some("cannot parse")))
        .collect();
    let findings: Vec<Value> = roots::findings(&project)
        .into_iter()
        .map(|((file, at), text)| {
            let source = &project.sources[file];
            let column = source.lines.column_utf16(&source.text, at) as usize + 1;
            let place = (source.lines.line(at) as usize, column);
            report::finding(&source.relative, COMMAND, place, None, &text, Map::new())
        })
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
