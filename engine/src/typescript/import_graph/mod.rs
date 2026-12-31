//! The import graph of a project and the places that break its rules, as dependency-cruiser finds them. Its module
//! walk, rules and report are ported from dependency-cruiser (MIT). What the engine does not follow is told as the
//! reason to run dependency-cruiser itself; the few files and names only it can read are asked for one batch at a time.
mod checks;
pub mod config;
mod conversation;
mod request;
mod rules;
mod walk;

use checks::{Checks, Cruised, Found};
use config::rules::{Rule, RuleSet};
use conversation::{Answer, Question, asked};
use request::Cruise;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{BufRead, BufWriter, Write};

/// `{"uncovered": reason}`, the report, or for the checks asked for those that failed.
#[derive(Serialize)]
#[serde(untagged)]
enum Told<'g> {
    Uncovered {
        uncovered: String,
    },
    Report(Report<'g>),
    #[serde(rename_all = "camelCase")]
    Checked {
        failed: BTreeMap<String, String>,
        modules: usize,
        handed_over: &'g [String],
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'g> {
    modules: &'g [rules::Reported<'g>],
    summary: Summary<'g>,
    handed_over: &'g [String],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary<'g> {
    violations: &'g [rules::Violation<'g>],
    rule_set_used: RuleSetUsed<'g>,
}

#[derive(Serialize)]
struct RuleSetUsed<'g> {
    forbidden: Vec<RuleUsed<'g>>,
    required: Vec<RuleUsed<'g>>,
}

#[derive(Serialize)]
struct RuleUsed<'g> {
    name: &'g str,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<&'g str>,
}

fn used(rules: &[Rule]) -> Vec<RuleUsed<'_>> {
    rules
        .iter()
        .map(|Rule { name, comment, .. }| RuleUsed {
            name,
            comment: comment.as_deref(),
        })
        .collect()
}

fn write(told: &Told) {
    let mut output = BufWriter::new(std::io::stdout().lock());
    let written = serde_json::to_writer(&mut output, told)
        .map_err(std::io::Error::from)
        .and_then(|()| writeln!(output))
        .and_then(|()| output.flush());
    if let Err(problem) = written {
        crate::cli::fail(&format!("typescript-import-graph: cannot write the graph: {problem}"));
    }
}

fn cruise(cruise: &Cruise, input: &mut impl BufRead) -> Result<(), String> {
    let mut ask = |questions: Vec<Question>| -> Result<Vec<Answer>, String> {
        asked(&questions, input, &mut std::io::stdout().lock())
    };
    let graph = walk::graph(cruise, &mut ask)?;
    let violations = rules::violations(
        &graph,
        &cruise.rules,
        &cruise.options,
        (&cruise.patterns, cruise.base()),
    )?;
    let RuleSet {
        forbidden, required, ..
    } = &cruise.rules;
    let comments = forbidden.iter().chain(required);
    let found = Found {
        modules: rules::reported_modules(&graph.modules, &cruise.options)?,
        violations,
        comments: comments
            .filter_map(|rule| Some((rule.name.as_str(), rule.comment.as_deref()?)))
            .collect(),
    };
    let report = Report {
        modules: &found.modules,
        summary: Summary {
            violations: &found.violations,
            rule_set_used: RuleSetUsed {
                forbidden: used(forbidden),
                required: used(required),
            },
        },
        handed_over: &graph.handed_over,
    };
    let Some(checks) = &cruise.checks else {
        write(&Told::Report(report));
        return Ok(());
    };
    let failed = Checks::read(checks)
        .and_then(|checks| {
            checks.keep(&report)?;
            checks.write(&found)
        })
        .unwrap_or_else(|problem| crate::cli::fail(&problem));
    write(&Told::Checked {
        failed,
        modules: found.modules.len(),
        handed_over: &graph.handed_over,
    });
    Ok(())
}

/// The checks of a report that dependency-cruiser wrote.
fn check(report: &str, checks: &str) -> Result<(), String> {
    let cruised = Cruised::read(report.as_ref())?;
    let found = cruised.found();
    let checks = Checks::read(checks.as_ref())?;
    write(&Told::Checked {
        failed: checks.write(&found)?,
        modules: found.modules.len(),
        handed_over: &[],
    });
    Ok(())
}

/// Reads a request from the first line of stdin and writes the report as the last line of stdout. A line
/// `{"questions": [...]}` before it wants a line with as many answers on stdin.
fn converse() {
    let mut input = std::io::stdin().lock();
    let mut line = String::new();
    let read = input.read_line(&mut line).map_err(|problem| problem.to_string());
    let request = read
        .and_then(|_| Cruise::read(&line))
        .unwrap_or_else(|problem| crate::cli::fail(&format!("typescript-import-graph: no request: {problem}")));
    if let Err(uncovered) = request.and_then(|request| cruise(&request, &mut input)) {
        write(&Told::Uncovered { uncovered });
    }
}

/// `typescript-import-graph`: makes the graph that the request on stdin asks for. With `--report <file>` and
/// `--checks <file>` it only checks a graph that dependency-cruiser made.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-import-graph", args);
    let (mut report, mut checks) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--report" => report = Some(arguments.value("--report")),
            "--checks" => checks = Some(arguments.value("--checks")),
            other => arguments.unknown(other),
        }
    }
    let Some(report) = report else {
        return converse();
    };
    let checks = arguments.required(checks, "--checks");
    if let Err(problem) = check(&report, &checks) {
        crate::cli::fail(&problem);
    }
}
