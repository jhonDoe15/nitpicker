//! `git-changes --request <file> [--out <file>]`: what a comparison reads from git. The request is
//! `{root, base?, configuredBase?, environment, staged, capture, projects, skips?, formatted}`. The answer holds the
//! chosen base, the comparison, the skip plan when `skips` is asked, the commit of the working tree when `capture` is
//! set, the changes from the merge base to that commit, or to HEAD, the changed lines of each project, and each of
//! the `formatted` texts as the comparison of two lines reads it.
mod base;
mod changes;
mod lines;
pub mod run;
mod skipping;
mod snapshot;
#[cfg(test)]
mod tests;

use crate::cli::args::{self, Args};
use crate::source_text;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const COMMAND: &str = "git-changes";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    root: String,
    #[serde(default)]
    base: Option<String>,
    #[serde(default)]
    configured_base: Option<String>,
    #[serde(default)]
    environment: HashMap<String, String>,
    #[serde(default)]
    staged: bool,
    #[serde(default)]
    skips: Option<skipping::Request>,
    #[serde(default)]
    capture: bool,
    #[serde(default)]
    projects: Vec<lines::Project>,
    #[serde(default)]
    formatted: Vec<Text>,
}

#[derive(Deserialize)]
struct Text {
    path: String,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    base: base::Choice,
    comparison: base::Comparison,
    #[serde(skip_serializing_if = "Option::is_none")]
    skip_plan: Option<skipping::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    working_tree_sha: Option<String>,
    changes: changes::Changes,
    changed_lines: Vec<Vec<lines::ChangedFile>>,
    formatted: Vec<String>,
}

fn answer(request: &Request) -> Result<Answer, run::Failure> {
    let root = Path::new(&request.root);
    let choice = base::choose(
        root,
        &base::Request {
            explicit: request.base.as_deref(),
            configured: request.configured_base.as_deref(),
            environment: &request.environment,
            staged: request.staged,
        },
    )?;
    let comparison = base::resolve(root, &choice.base_ref)?;
    let working_tree_sha = match request.capture {
        true => Some(snapshot::capture(root, &comparison.head_sha)?),
        false => None,
    };
    let head = working_tree_sha.as_deref().unwrap_or(&comparison.head_sha);
    let changes = changes::read(root, &comparison.merge_base_sha, head)?;
    let range = lines::Range {
        root,
        merge_base: &comparison.merge_base_sha,
        head,
    };
    let changed_lines = request
        .projects
        .iter()
        .map(|project| lines::read(&range, project))
        .collect::<Result<_, _>>()?;
    let commits = (comparison.merge_base_sha.as_str(), head);
    let skip_plan = request
        .skips
        .as_ref()
        .map(|skips| skipping::plan(root, commits, &changes, skips));
    Ok(Answer {
        base: choice,
        skip_plan,
        comparison,
        working_tree_sha,
        changes,
        changed_lines,
        formatted: request
            .formatted
            .iter()
            .map(|line| source_text::formatted(&line.text, &line.path))
            .collect(),
    })
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new(COMMAND, rest);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let text = args::read(&arguments.required(request, "--request"));
    let request: Request =
        serde_json::from_str(&text).unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: bad request: {problem}")));
    let answer = answer(&request).unwrap_or_else(|failure| args::fail(&failure.message));
    args::emit(out.as_deref(), &serde_json::to_string(&answer).expect("strings"));
}
