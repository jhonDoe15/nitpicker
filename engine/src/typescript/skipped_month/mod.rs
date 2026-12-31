mod after;
mod callers;
mod judge;
mod names;
mod paths;
mod place;
mod start;
mod step;

use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::is_generated;
use crate::typescript::ParsedFile;
use crate::typescript::failures::reads::links::{Asked, Files, Key, Scope};
use crate::typescript::resolve::{take_unread, with_side_parsed};
use crate::typescript::support::each_file::is_own_code;
use crate::typescript::support::nodes::Nodes;
use callers::{Given, Param};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use start::Dates;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "skipped-month";
const MAX_STEPS_PER_FILE: usize = 200;

struct Row {
    file: String,
    at: (usize, usize),
    message: String,
    param: Option<Param>,
}

struct Project {
    root: PathBuf,
    files: Files,
}

fn may_step(text: &str) -> bool {
    (text.contains("getMonth()") || text.contains("getUTCMonth()"))
        && ["setMonth(", "setUTCMonth(", "getDate()", "getUTCDate()"]
            .iter()
            .any(|sign| text.contains(sign))
}

impl Project {
    fn read<R: Default>(
        &self,
        relative: &str,
        wanted: impl Fn(&Path, &str) -> bool,
        found: impl FnOnce(&ParsedFile, &Scope<'_, '_>) -> R,
    ) -> Result<R, Value> {
        let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
        if !crate::context::command::inside(relative) {
            return Err(lost("outside the project"));
        }
        let path = self.root.join(relative);
        let Some(text) = read_text(&path) else {
            return Err(lost("cannot read"));
        };
        if is_generated(&text) || !wanted(&path, &text) {
            return Ok(R::default());
        }
        let read = crate::engine::guard::file(COMMAND, relative, || {
            with_side_parsed(&path.to_string_lossy(), &text, |parsed| {
                let nodes = Nodes::of(parsed.program);
                found(
                    parsed,
                    &Scope {
                        files: &self.files,
                        nodes: &nodes,
                        file: &path,
                    },
                )
            })
        });
        take_unread();
        read.map_err(|why| lost(&why))?.ok_or_else(|| lost("cannot parse"))
    }

    fn rows(&self, relative: &str) -> Result<Vec<Row>, Value> {
        self.read(
            relative,
            |_, text| may_step(text),
            |parsed, scope| rows(relative, parsed, scope),
        )
    }

    fn given(&self, names: &[String], rows: &[Row]) -> Given {
        let mut asked: HashMap<Key, HashSet<usize>> = HashMap::new();
        for (key, index) in rows.iter().filter_map(|row| row.param.as_ref()) {
            asked.entry(key.clone()).or_default().insert(*index);
        }
        if asked.is_empty() {
            return Given::default();
        }
        let files = Asked::of(asked.keys());
        let read = names.par_iter().map(|name| {
            let found = |_: &ParsedFile, scope: &Scope<'_, '_>| callers::given(scope.nodes, scope, &asked);
            self.read(name, |path, text| files.is_in(path, text), found)
                .unwrap_or_default()
        });
        read.reduce(Given::default, |mut all, more| {
            all.add(more);
            all
        })
    }
}

fn rows(relative: &str, parsed: &ParsedFile, scope: &Scope<'_, '_>) -> Vec<Row> {
    let nodes = scope.nodes;
    let dates = Dates::new(nodes);
    let found = step::all(nodes)
        .into_iter()
        .take(MAX_STEPS_PER_FILE)
        .filter_map(|step| {
            let found = judge::judge(&dates, &step)?;
            let start = step.span.start;
            Some(Row {
                file: relative.to_string(),
                at: (
                    parsed.lines.line(start) as usize,
                    parsed.lines.column_utf16(parsed.text, start) as usize + 1,
                ),
                message: judge::message(&dates, &step, &found.kind),
                param: found.param.and_then(|symbol| callers::param(nodes, scope, symbol)),
            })
        });
    found.collect()
}

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, is_own_code);
    let checked = Project {
        root: project,
        files: Files::default(),
    };
    let (mut rows, mut hand_backs) = (Vec::new(), Vec::new());
    let read: Vec<_> = names.par_iter().map(|name| checked.rows(name)).collect();
    for result in read {
        match result {
            Ok(found) => rows.extend(found),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    let given = checked.given(&names, &rows);
    rows.retain(|row| row.param.as_ref().is_none_or(|param| !given.is_first(param)));
    let findings: Vec<Value> = rows
        .iter()
        .map(|row| report::finding(&row.file, COMMAND, row.at, None, &row.message, Map::new()))
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
