use crate::context::calls::unused;
use crate::engine::report;
use crate::typescript::calls::{self, Request};
use crate::typescript::context::Package;
use serde_json::json;

const PASS: &str = "call-sites";

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {PASS}: {reason}"))
}

fn listed(file: &str) -> Vec<String> {
    let text = crate::cli::args::read(file);
    text.lines().filter(|line| !line.trim().is_empty()).map(|line| line.replace('\\', "/")).collect()
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut project, mut files, mut packages) = (None, None, None, None);
    let (mut tests, mut entries) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            "--packages" => packages = Some(arguments.value("--packages")),
            "--tests" => tests = Some(arguments.value("--tests")),
            "--entries" => entries = Some(arguments.value("--entries")),
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let project = std::path::absolute(&project).unwrap_or_else(|problem| usage(&format!("{project}: {problem}")));
    let packages: Vec<Package> = packages.map_or_else(Vec::new, |file| {
        let request = crate::cli::args::read(&file);
        serde_json::from_str(&request).unwrap_or_else(|problem| usage(&format!("{file}: {problem}")))
    });
    let request = Request {
        project: &project,
        files: listed(&list),
        packages,
        tests: tests.map_or_else(Vec::new, |file| listed(&file)),
        entries: entries.map_or_else(Vec::new, |file| listed(&file)),
    };
    let (facts, hand_backs) = calls::facts(&request);
    let tests = request.tests.iter().map(String::as_str).collect();
    let unused = unused::results(&facts.functions, &tests);
    let body = json!({
        "language": "typescript",
        "functions": facts.functions,
        "library": facts.library,
        "unusedResults": unused,
    });
    let output = report::facts(PASS, hand_backs, body);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
