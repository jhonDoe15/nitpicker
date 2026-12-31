//! `git-changes --request <file> [--out <file>]`: what a comparison reads from git. The request is
//! `{root, base, capture}`; the answer holds the comparison, the commit of the working tree when `capture` is set,
//! and the changes from the merge base to that commit, or to HEAD.
mod changes;
mod comparison;
mod run;
mod snapshot;
#[cfg(test)]
mod tests;

use crate::cli::args::{self, Args};
use serde::{Deserialize, Serialize};
use std::path::Path;

const COMMAND: &str = "git-changes";

#[derive(Deserialize)]
struct Request {
    root: String,
    base: String,
    #[serde(default)]
    capture: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    comparison: comparison::Comparison,
    #[serde(skip_serializing_if = "Option::is_none")]
    working_tree_sha: Option<String>,
    changes: changes::Changes,
}

fn answer(request: &Request) -> Result<Answer, run::Failure> {
    let root = Path::new(&request.root);
    let comparison = comparison::resolve(root, &request.base)?;
    let working_tree_sha = match request.capture {
        true => Some(snapshot::capture(root, &comparison.head_sha)?),
        false => None,
    };
    let head = working_tree_sha.as_deref().unwrap_or(&comparison.head_sha);
    let changes = changes::read(root, &comparison.merge_base_sha, head)?;
    Ok(Answer {
        comparison,
        working_tree_sha,
        changes,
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
