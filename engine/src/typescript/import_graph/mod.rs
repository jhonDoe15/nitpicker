//! The import graph of a project and the places that break its rules, as dependency-cruiser finds them. Its module
//! walk, rules and report are ported from dependency-cruiser (MIT). What the engine does not follow is told as the
//! reason to run dependency-cruiser itself; the few files and names only it can read are asked for one batch at a time.
pub mod config;
mod conversation;
mod request;
mod rules;
mod walk;

use config::rules::Rule;
use conversation::{Answer, Question, asked};
use request::Cruise;
use serde::Serialize;
use std::io::{BufRead, BufWriter, Write};

/// `{"uncovered": reason}`, or the report.
#[derive(Serialize)]
#[serde(untagged)]
enum Told<'g> {
    Uncovered {
        uncovered: String,
    },
    Report(Report<'g>),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'g> {
    modules: Vec<rules::Reported<'g>>,
    summary: Summary<'g>,
    handed_over: &'g [String],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary<'g> {
    violations: Vec<rules::Violation<'g>>,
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
    write(&Told::Report(Report {
        modules: rules::reported_modules(&graph.modules, &cruise.options)?,
        summary: Summary {
            violations,
            rule_set_used: RuleSetUsed {
                forbidden: used(&cruise.rules.forbidden),
                required: used(&cruise.rules.required),
            },
        },
        handed_over: &graph.handed_over,
    }));
    Ok(())
}

/// `typescript-import-graph`: reads a request from the first line of stdin and writes the report as the last line of
/// stdout. A line `{"questions": [...]}` before it wants a line with as many answers on stdin.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-import-graph", args);
    if let Some(argument) = arguments.next() {
        arguments.unknown(&argument);
    }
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
