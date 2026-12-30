//! `typescript-lint-plan`: which files a lint checks, and with which rules. The first line of stdin says what is
//! linted, the rest is the lint config as data. Without a config the answer is the list of the files.
use super::decorated::is_decorated;
use super::groups::{LintConfig, planned};
use crate::cli::args::{self, Args, fail};
use crate::typescript::lint_policy;
use crate::typescript::minimatch::files_named;
use serde::Deserialize;
use std::borrow::Cow;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Request {
    root: PathBuf,
    /// Whether the config is that of nitpicker's own policy: the rest of stdin is then what the policy asks about
    /// the project.
    #[serde(default)]
    shipped: bool,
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
    let config = if request.shipped {
        Cow::Owned(lint_policy::config(&request.root, config)?)
    } else {
        Cow::Borrowed(config)
    };
    let config: LintConfig = serde_json::from_str(&config).map_err(bad)?;
    let plan = planned(&config, files, |file| is_decorated(&request.root, file))?;
    serde_json::to_string(&plan).map_err(|problem| problem.to_string())
}

/// Answers what stdin asks: a line that says which project it is about, and what is told about it.
fn answer_stdin(command: &'static str, rest: &[String], answer: impl Fn(&str, &str) -> Result<String, String>) {
    let mut arguments = Args::new(command, rest);
    if let Some(argument) = arguments.next() {
        arguments.unknown(&argument);
    }
    let text = std::io::read_to_string(std::io::stdin())
        .unwrap_or_else(|problem| fail(&format!("{command}: cannot read stdin: {problem}")));
    let (request, told) = text.split_once('\n').unwrap_or((&text, ""));
    match answer(request, told) {
        Ok(text) => args::emit(None, &text),
        Err(problem) => fail(&problem),
    }
}

pub fn run(rest: &[String]) {
    answer_stdin("typescript-lint-plan", rest, answer);
}

/// `typescript-lint-policy`: the entries of nitpicker's own lint policy for the project in the folder that the first
/// line of stdin names as a JSON text. The rest of stdin is what the policy asks about the project.
pub fn run_policy(rest: &[String]) {
    answer_stdin("typescript-lint-policy", rest, |root, asked| {
        let root: PathBuf = serde_json::from_str(root).map_err(|problem| format!("bad request: {problem}"))?;
        lint_policy::entries(&root, asked)
    });
}
