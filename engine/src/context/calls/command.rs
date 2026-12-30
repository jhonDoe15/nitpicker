use crate::cli::args::listed_files;
use crate::context::calls::callers::{repeated, unread};
use crate::context::calls::{needless, unused};
use crate::engine::{Options, report};
use crate::typescript::calls::{self, Request};
use crate::typescript::context::Package;
use crate::{context::calls::Facts, java, rust};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

const PASS: &str = "call-sites";

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {PASS}: {reason}"))
}

#[derive(Default)]
struct Given {
    out: Option<String>,
    project: Option<String>,
    files: Option<String>,
    packages: Option<String>,
    tests: Vec<String>,
    entries: Vec<String>,
    published: Vec<String>,
    other: Vec<String>,
    library: Vec<String>,
    callers: Vec<String>,
    language: &'static str,
    rules_only: bool,
    options: Options,
}

fn given(args: &[String]) -> (crate::cli::Args, Given) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let mut given = Given::default();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => given.out = Some(arguments.value("--out")),
            "--project" => given.project = Some(arguments.value("--project")),
            "--files" => given.files = Some(arguments.value("--files")),
            "--packages" => given.packages = Some(arguments.value("--packages")),
            "--tests" => given.tests = listed_files(&arguments.value("--tests")),
            "--entries" => given.entries = listed_files(&arguments.value("--entries")),
            "--published" => given.published = listed_files(&arguments.value("--published")),
            "--other" => given.other = listed_files(&arguments.value("--other")),
            "--callers" => given.callers = listed_files(&arguments.value("--callers")),
            "--library" => given.library = listed_files(&arguments.value("--library")),
            "--rules-only" => given.rules_only = true,
            "--language" => {
                given.language = match arguments.value("--language").as_str() {
                    "java" => "java",
                    "rust" => "rust",
                    "typescript" => "typescript",
                    other => usage(&format!("unknown language {other}")),
                }
            }
            _ if java::settings::argument(&mut arguments, &argument, &mut given.options) => {}
            _ => arguments.unknown(&argument),
        }
    }
    (arguments, given)
}

fn java_facts(project: &Path, files: Vec<String>, given: Given) -> (Facts, Vec<Value>) {
    java::calls::facts(&java::calls::Request {
        project,
        files,
        tests: given.tests,
        entries: given.entries,
        published: given.published,
        other: given.other,
        library: given.library,
        options: given.options,
    })
}

fn rust_facts(project: &Path, files: Vec<String>, given: Given) -> (Facts, Vec<Value>) {
    rust::calls::facts(&rust::calls::Request {
        project,
        files,
        tests: given.tests,
        entries: given.entries,
        published: given.published,
        other: given.other,
    })
}

fn typescript_facts(project: &Path, files: Vec<String>, given: Given) -> (Facts, Vec<Value>) {
    let packages: Vec<Package> = given.packages.map_or_else(Vec::new, |file| {
        let request = crate::cli::args::read(&file);
        serde_json::from_str(&request).unwrap_or_else(|problem| usage(&format!("{file}: {problem}")))
    });
    let request = Request {
        project,
        files,
        packages,
        tests: given.tests,
        entries: given.entries,
        callers: given.callers,
    };
    let read = calls::read_all(&request, &mut HashMap::new());
    calls::facts(&request, read)
}

pub fn run(args: &[String]) {
    let (arguments, mut given) = given(args);
    let out = arguments.required(given.out.take(), "--out");
    let project = arguments.required(given.project.take(), "--project");
    let files = listed_files(&arguments.required(given.files.take(), "--files"));
    let project = std::path::absolute(&project).unwrap_or_else(|problem| usage(&format!("{project}: {problem}")));
    let language = if given.language.is_empty() {
        "typescript"
    } else {
        given.language
    };
    let (tests, rules_only) = (given.tests.clone(), given.rules_only);
    let (facts, hand_backs) = match language {
        "java" => java_facts(&project, files, given),
        "rust" => rust_facts(&project, files, given),
        _ => typescript_facts(&project, files, given),
    };
    let tests = tests.iter().map(String::as_str).collect();
    let unused = unused::results(&facts.functions, &tests);
    let functions = if language == "typescript" {
        facts.functions.as_slice()
    } else {
        &[]
    };
    let needless = needless::parameters(functions, &tests);
    let repeated = repeated::steps(functions, &tests);
    let unread = unread::fields(functions, &tests);
    let mut body = json!({
        "language": language,
        "unusedResults": unused,
        "needlessParameters": needless,
        "repeatedSteps": repeated,
        "unreadFields": unread,
    });
    if !rules_only {
        body["functions"] = json!(facts.functions);
        body["library"] = json!(facts.library);
    }
    let output = report::facts(PASS, hand_backs, body);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
