//! `stored-secret-in-response`: a row that goes to the client with its password hash or another stored secret.
mod answers;
mod eval;
mod libraries;
mod load;
mod message;
mod models;
mod names;
mod state;
mod value;

use crate::engine::report::{self, Reason};
use regex::Regex;
use serde_json::{Map, Value, json};
use state::answering::Finding;
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub(super) const COMMAND: &str = "stored-secret-in-response";

static MAY_HOLD_ONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)passw|pwd|token|secret|backup_?codes|recovery_?codes").expect("valid"));

type Places<'a> = BTreeMap<(usize, u32), (Vec<String>, &'a Finding)>;

/// One place for everything that was found there.
fn places(all: &[Finding]) -> Places<'_> {
    let mut places: Places = BTreeMap::new();
    for finding in all {
        let place = places
            .entry((finding.module, finding.at))
            .or_insert_with(|| (Vec::new(), finding));
        merge(&mut place.0, &finding.columns);
    }
    places
}

fn merge(columns: &mut Vec<String>, more: &[String]) {
    for column in more {
        if !columns.contains(column) {
            columns.push(column.clone());
        }
    }
}

/// The columns as the row declares them.
fn in_order(row: &value::Row, mut columns: Vec<String>) -> Vec<String> {
    columns.sort_by_key(|column| row.secrets.iter().position(|one| one == column).unwrap_or(usize::MAX));
    columns
}

fn reported(project: &load::Project, ((module, at), columns): ((usize, u32), Vec<String>), finding: &Finding) -> Value {
    let source = &project.sources[module];
    let column = source.lines.column_utf16(&source.text, at) as usize + 1;
    let place = (source.lines.line(at) as usize, column);
    let query = finding.row.query.as_ref().filter(|site| site.module != module);
    let query = query.map(|site| project.sources[site.module].relative.as_str());
    let columns = in_order(&finding.row, columns);
    let told = message::Told {
        secrets: &columns,
        query_file: query,
        token: finding.token,
        excluding: finding.excluding,
    };
    let text = message::message(&finding.row, &told);
    let mut data = Map::new();
    data.insert(
        "subject".to_string(),
        json!(format!("{}.{}", finding.row.model, columns.join(","))),
    );
    report::finding(&source.relative, COMMAND, place, None, &text, data)
}

fn findings(project: &load::Project) -> Vec<Value> {
    let mut machine = eval::Machine::new(project);
    models::prisma::read(&project.schema, &mut machine.models);
    machine.run_project();
    places(&machine.found.all)
        .into_iter()
        .map(|(place, (columns, finding))| reported(project, (place, columns), finding))
        .collect()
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
    crate::cli::args::write(&out, &format!("{output}\n"));
}
