//! `project-checks` calls as units of a run's session: `<id>.project-checks.json` in the inbox names the steps file,
//! and the file that says how each step ended.
use crate::cli::{args, fail};
use crate::engine::session::{Estimate, Served, Units};
use crate::engine::{files, guard};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const SUFFIX: &str = "project-checks.json";

const PATHS: [&str; 10] = [
    "--ask",
    "--excepted",
    "--files",
    "--in",
    "--modules",
    "--out",
    "--project",
    "--request",
    "--requests",
    "--tree",
];

const SERVED: &[&str] = &[
    "condition-rules",
    "failed-read-as-empty",
    "files-with-words",
    "helpers",
    "ignored-falsy-value",
    "list-item-fetch",
    "lossy-json-type",
    "no-imported-state-change",
    "overwritten-merge",
    "overwritten-optional-spread",
    "payment-amount-from-request",
    "request-without-route",
    "rescanned-stream-text",
    "server-action-without-auth",
    "settled-files",
    "skipped-month",
    "skipped-request-validation",
    "stale-prop-copy",
    "stated-values",
    "typescript-convention-evidence",
    "typescript-functions",
    "typescript-loaded-folders",
    "typescript-loaded-packages",
    "typescript-module-links",
    "typescript-renamed",
    "typescript-runner",
    "unchanged-search-in-loop",
    "undefined-client-env",
    "unrounded-cents",
    "work-outlives-timeout",
];

pub struct ProjectChecks;

pub static SESSION_UNITS: ProjectChecks = ProjectChecks;

struct Request {
    steps: String,
    out: String,
    crashes: Option<PathBuf>,
}

fn request(path: &Path) -> Result<Request, String> {
    let text = std::fs::read_to_string(path).map_err(|problem| problem.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|problem| problem.to_string())?;
    let of = |key: &str| {
        let path = value[key].as_str().ok_or_else(|| format!("no {key}"))?;
        Path::new(path)
            .is_absolute()
            .then(|| String::from(path))
            .ok_or_else(|| format!("{path} is not an absolute path"))
    };
    Ok(Request {
        steps: of("steps")?,
        out: of("out")?,
        crashes: value["crashes"].as_str().map(PathBuf::from),
    })
}

/// Refuses a call whose answer could depend on the folder the caller runs in, or that names a command which is not
/// safe beside other calls in one process.
fn served(steps: &str) -> Result<(), String> {
    for line in args::read(steps).lines() {
        let words: Vec<String> = serde_json::from_str(line).map_err(|problem| problem.to_string())?;
        let command = words.first().map(String::as_str).unwrap_or_default();
        if !SERVED.contains(&command) {
            return Err(format!("{command} runs in a process of its own"));
        }
        let relative = words
            .windows(2)
            .find(|pair| PATHS.contains(&pair[0].as_str()) && !Path::new(&pair[1]).is_absolute());
        if let Some(pair) = relative {
            return Err(format!("{} is not an absolute path", pair[1]));
        }
        if !words.iter().any(|word| word == "--out") {
            return Err(format!("{command} would print its answer"));
        }
    }
    Ok(())
}

impl Units for ProjectChecks {
    fn suffix(&self) -> &'static str {
        SUFFIX
    }

    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    fn estimate(&self, _request: &Path) -> Estimate {
        Estimate::default()
    }

    fn serve(&self, path: &Path) -> Served {
        let failed = |problem: String| -> ! { fail(&format!("session: project-checks: {problem}")) };
        let request = request(path).unwrap_or_else(|problem| failed(problem));
        served(&request.steps).unwrap_or_else(|problem| failed(problem));
        let arguments = ["--steps", &request.steps, "--out", &request.out].map(String::from);
        files::keep();
        rayon::broadcast(|_| guard::log_crashes_to(request.crashes.clone()));
        super::run(&arguments);
        Served::default()
    }

    fn keep(&self) {}

    fn evict(&self, _named: &HashSet<PathBuf>, free: u64) -> (usize, u64) {
        files::evict(free)
    }

    fn store(&self) -> Value {
        let (reads, reused, held) = files::totals();
        serde_json::json!({ "filesRead": reads, "filesReused": reused, "fileMbHeld": held >> 20 })
    }

    fn store_line(&self) -> String {
        let (reads, reused, _) = files::totals();
        if reads == 0 {
            String::new()
        } else {
            format!("files read {reads}, used again {reused}")
        }
    }

    fn classes_read(&self) -> u64 {
        0
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
