use super::file;
use crate::cli::args;
use crate::engine::report;
use crate::mirrored::in_tests;
use serde_json::{Map, Value, json};
use std::path::Path;

const PASS: &str = "mock-assertions";
const RULE: &str = "test-asserts-a-mock";

fn findings(root: &Path, listed: &[String]) -> Vec<Value> {
    let mut found = Vec::new();
    for name in listed
        .iter()
        .filter(|name| name.ends_with(".java") && in_tests(name))
    {
        let Ok(bytes) = std::fs::read(root.join(name)) else {
            continue;
        };
        for (line, mock) in file::asserted_mocks(&String::from_utf8_lossy(&bytes)) {
            let message = format!(
                "This asserts what the mock {mock} returns, so it passes whatever the code under \
                 test does. Assert what production code returned or changed."
            );
            found.push(report::finding(
                name,
                RULE,
                (line, 1),
                None,
                &message,
                Map::new(),
            ));
        }
    }
    found
}

pub fn run(rest: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, rest);
    let (mut root, mut files, mut out) = (None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--root" => root = Some(arguments.value("--root")),
            "--files" => files = Some(arguments.value("--files")),
            "--out" => out = Some(arguments.value("--out")),
            _ => arguments.unknown(&argument),
        }
    }
    let root = arguments.required(root, "--root");
    let files = arguments.required(files, "--files");
    let listed: Vec<String> = args::lines(&files)
        .iter()
        .map(|line| line.trim().replace('\\', "/"))
        .collect();
    let mut report = report::header(PASS);
    report["findings"] = json!(findings(Path::new(&root), &listed));
    args::emit(out.as_deref(), &report.to_string());
}
