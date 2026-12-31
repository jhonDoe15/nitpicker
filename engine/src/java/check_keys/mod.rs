//! `check-keys --request <file> --out <file>`: one key per check, over its values and the content of its paths.
mod digests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Request {
    base: Value,
    checks: Vec<Check>,
}

#[derive(Deserialize)]
struct Check {
    name: String,
    values: Value,
    paths: Vec<String>,
}

#[derive(Default, Serialize)]
struct Answer {
    keys: BTreeMap<String, String>,
    unread: BTreeMap<String, String>,
}

fn answer(request: &Request, build: &str) -> Answer {
    let paths: BTreeSet<&str> = request
        .checks
        .iter()
        .flat_map(|check| &check.paths)
        .map(String::as_str)
        .collect();
    let digests: BTreeMap<&str, Result<String, String>> = paths
        .into_par_iter()
        .map(|path| {
            (
                path,
                digests::digest(Path::new(path)).map_err(|problem| format!("{path}: {problem}")),
            )
        })
        .collect();
    let mut answer = Answer::default();
    for check in &request.checks {
        let read: Result<Vec<(&str, &String)>, &String> = check
            .paths
            .iter()
            .map(|path| digests[path.as_str()].as_ref().map(|digest| (path.as_str(), digest)))
            .collect();
        match read {
            Ok(read) => {
                let text = serde_json::json!([build, request.base, check.name, check.values, read]).to_string();
                answer
                    .keys
                    .insert(check.name.clone(), format!("{:x}", Sha256::digest(text)));
            }
            Err(problem) => {
                answer.unread.insert(check.name.clone(), problem.clone());
            }
        }
    }
    answer
}

fn fail(why: &str) -> ! {
    crate::engine::stop::stop(
        crate::cli::args::HANDED_BACK,
        &format!("nitpicker-engine: check-keys: {why}"),
    )
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("check-keys", args);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            _ => fail(&format!("unknown argument {argument}")),
        }
    }
    let request = arguments.required(request, "--request");
    let out = arguments.required(out, "--out");
    let text = std::fs::read_to_string(&request).unwrap_or_else(|problem| fail(&format!("{request}: {problem}")));
    let request: Request = serde_json::from_str(&text).unwrap_or_else(|problem| fail(&problem.to_string()));
    let answer = answer(&request, env!("NITPICKER_ENGINE_BUILD_ID"));
    let text = serde_json::to_string(&answer).unwrap_or_else(|problem| fail(&problem.to_string()));
    std::fs::write(&out, text).unwrap_or_else(|problem| fail(&format!("{out}: {problem}")));
}
