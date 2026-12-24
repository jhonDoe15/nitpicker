//! `stored-secret-in-response`: a row that goes to the client with its password hash or another stored secret.
mod answers;
mod eval;
mod libraries;
mod load;
mod message;
mod models;
mod names;
mod value;

use crate::engine::report::{self, Reason};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub(super) const COMMAND: &str = "stored-secret-in-response";

static MAY_HOLD_ONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)passw|pwd|token|secret|backup_?codes|recovery_?codes").expect("valid"));

fn findings(project: &load::Project) -> Vec<Value> {
    let mut machine = eval::Machine::new(project);
    models::prisma::read(&project.schema, &mut machine.models);
    machine.run_project();
    let mut places: BTreeMap<(usize, u32), (Vec<String>, &answers::Finding)> = BTreeMap::new();
    for finding in &machine.found.all {
        let place = places
            .entry((finding.module, finding.at))
            .or_insert_with(|| (Vec::new(), finding));
        for column in &finding.columns {
            if !place.0.contains(column) {
                place.0.push(column.clone());
            }
        }
    }
    let mut found = Vec::new();
    for ((module, at), (columns, finding)) in places {
        let source = &project.sources[module];
        let column = source.lines.column_utf16(&source.text, at) as usize + 1;
        let place = (source.lines.line(at) as usize, column);
        let query = finding.row.query.as_ref().filter(|(_, written)| *written != module);
        let query = query.map(|(_, written)| project.sources[*written].relative.as_str());
        let columns = in_order(&finding.row, columns);
        let text = message::message(&finding.row, &columns, query, finding.token, finding.excluding);
        let mut data = Map::new();
        data.insert(
            "subject".to_string(),
            json!(format!("{}.{}", finding.row.model, columns.join(","))),
        );
        found.push(report::finding(&source.relative, COMMAND, place, None, &text, data));
    }
    found
}

/// The columns as the row declares them.
fn in_order(row: &value::Row, mut columns: Vec<String>) -> Vec<String> {
    columns.sort_by_key(|column| row.secrets.iter().position(|one| one == column).unwrap_or(usize::MAX));
    columns
}

pub fn run(args: &[String]) {
    let crate::cli::typescript::ListedProject { out, project, names } =
        crate::cli::typescript::ListedProject::read(COMMAND, args, load::considered);
    let project = std::path::absolute(&project).unwrap_or(project);
    let (project, lost) = load::Project::read(&project, &names);
    let hand_backs: Vec<Value> = lost
        .iter()
        .map(|name| report::fact_hand_back(name, Reason::Unparsed, Some("cannot parse")))
        .collect();
    let may_hold = MAY_HOLD_ONE.is_match(&project.schema)
        || project.sources.iter().any(|source| MAY_HOLD_ONE.is_match(&source.text));
    let findings = if may_hold { findings(&project) } else { Vec::new() };
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
