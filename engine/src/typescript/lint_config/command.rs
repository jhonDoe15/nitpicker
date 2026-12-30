//! `typescript-lint-plan`: which files a lint checks, and with which rules. The first line of stdin says what is
//! linted, the rest is the lint config as data. Without a config the answer is the list of the files.
use super::decorated::is_decorated;
use super::groups::{LintConfig, planned};
use crate::cli::args::{self, Args, fail};
use crate::typescript::minimatch::files_named;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Request {
    root: PathBuf,
    #[serde(flatten)]
    linted: Linted,
}

/// The files a lint is about, relative to its root.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Linted {
    /// Those that the globs name.
    Patterns(Vec<String>),
    Files(Vec<String>),
}

fn answer(request: &str, config: &str) -> Result<String, String> {
    let bad = |problem: serde_json::Error| format!("the engine is older than this nitpicker: bad request: {problem}");
    let request: Request = serde_json::from_str(request).map_err(bad)?;
    let files = match request.linted {
        Linted::Patterns(globs) => files_named(&request.root, &globs)?,
        Linted::Files(files) => files,
    };
    if config.trim().is_empty() {
        return serde_json::to_string(&files).map_err(|problem| problem.to_string());
    }
    let config: LintConfig = serde_json::from_str(config).map_err(bad)?;
    let plan = planned(&config, files, |file| is_decorated(&request.root, file))?;
    serde_json::to_string(&plan).map_err(|problem| problem.to_string())
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new("typescript-lint-plan", rest);
    if let Some(argument) = arguments.next() {
        arguments.unknown(&argument);
    }
    let text = std::io::read_to_string(std::io::stdin())
        .unwrap_or_else(|problem| fail(&format!("typescript-lint-plan: cannot read stdin: {problem}")));
    let (request, config) = text.split_once('\n').unwrap_or((&text, ""));
    match answer(request, config) {
        Ok(plan) => args::emit(None, &plan),
        Err(problem) => fail(&problem),
    }
}
