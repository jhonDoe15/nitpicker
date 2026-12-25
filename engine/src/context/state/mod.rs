pub mod facts;
mod java;
mod paths;
mod rust;
mod typescript;

use crate::context::calls::skipped_check;
use crate::engine::finding::Finding;
use crate::engine::report::{self, Reason};
use crate::engine::source::SourceFile;
use crate::engine::{self, Language};
use facts::Owner;
use rayon::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::path::Path;

const PASS: &str = "state";
const LANGUAGES: &[&str] = &["java", "rust", "typescript"];

#[derive(Serialize)]
struct FileState {
    file: String,
    owners: Vec<Owner>,
}

fn read_java(project: &Path, relative: &str) -> Result<FileState, Value> {
    read_tree(project, relative, &crate::java::Java, java::of)
}

fn read_rust(project: &Path, relative: &str) -> Result<FileState, Value> {
    read_tree(project, relative, &crate::rust::Rust, rust::of)
}

fn parsed_tree(project: &Path, relative: &str, language: &dyn Language) -> Result<SourceFile, Value> {
    let lost = |detail: &str| Err(report::fact_hand_back(relative, Reason::Unparsed, Some(detail)));
    if !crate::context::command::inside(relative) {
        return lost("outside the project");
    }
    let Some(file) = engine::runner::parse(&project.join(relative), language) else {
        return lost("cannot read");
    };
    if language.broken(&file) {
        return lost("syntax error");
    }
    if !engine::guard::within_limit(&file.tree) {
        return lost(engine::guard::TOO_DEEP);
    }
    Ok(file)
}

fn read_tree(
    project: &Path,
    relative: &str,
    language: &dyn Language,
    lower: fn(&SourceFile) -> Vec<facts::Declared>,
) -> Result<FileState, Value> {
    let file = parsed_tree(project, relative, language)?;
    let lost = |detail: &str| Err(report::fact_hand_back(relative, Reason::Unparsed, Some(detail)));
    let owners = engine::guard::file(PASS, relative, || lower(&file).into_iter().map(paths::owner).collect());
    match owners {
        Ok(owners) => Ok(FileState {
            file: relative.to_string(),
            owners,
        }),
        Err(reason) => lost(&reason),
    }
}

fn read_typescript(project: &Path, relative: &str) -> Result<FileState, Value> {
    let lost = |detail: &str| Err(report::fact_hand_back(relative, Reason::Unparsed, Some(detail)));
    if !crate::context::command::inside(relative) {
        return lost("outside the project");
    }
    let path = project.join(relative);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return lost("cannot read");
    };
    let parsed = engine::guard::file(PASS, relative, || {
        crate::typescript::with_parsed(&path.to_string_lossy(), &text, |file| {
            let broken = file.panicked || !file.errors.is_empty();
            (!broken).then(|| typescript::of(file).into_iter().map(paths::owner).collect())
        })
    });
    match parsed {
        Ok(Some(owners)) => Ok(FileState {
            file: relative.to_string(),
            owners,
        }),
        Ok(None) => lost("syntax error"),
        Err(reason) => lost(&reason),
    }
}

fn finding(file: &str, line: usize, message: String) -> Finding {
    let rule = "state/write".to_string();
    let file = file.into();
    Finding {
        file,
        line,
        column: 1,
        rule,
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}

fn findings(states: &[FileState]) -> Vec<Finding> {
    let mut found = Vec::new();
    for state in states {
        for owner in &state.owners {
            let closed = |name: &str| {
                owner
                    .fields
                    .iter()
                    .any(|field| field.name == name && field.open.is_none())
            };
            for write in owner.writes.iter().filter(|write| closed(&write.field)) {
                let method = &owner.methods[write.method];
                let message = format!("{}.{} is written in {}", owner.name, write.field, method.name);
                found.push(finding(
                    method.file.as_deref().unwrap_or(&state.file),
                    write.line,
                    message,
                ));
            }
        }
    }
    found
}

fn skipped_checks(states: &[FileState], sources: java::project::Request<'_>) -> Vec<Finding> {
    let java::project::Request {
        project,
        files,
        published,
        other,
        options,
    } = sources;
    let tests = files.iter().filter(|file| in_tests(file)).cloned().collect();
    let request = crate::java::calls::Request {
        project,
        files,
        tests,
        entries: Vec::new(),
        published,
        other,
        library: Vec::new(),
        options,
    };
    let (calls, _) = crate::java::calls::facts(&request);
    let used = skipped_check::Used::new(&calls.functions);
    let owners = states
        .iter()
        .flat_map(|state| state.owners.iter().map(move |owner| (&state.file, owner)));
    let found = owners.flat_map(|(file, owner)| skipped_check::findings(file, owner, &used));
    found.filter(|finding| !in_tests(&finding.file)).collect()
}

fn in_tests(file: &str) -> bool {
    file.starts_with("src/test/") || file.contains("/src/test/")
}

fn usage(reason: &str) -> ! {
    engine::stop::stop(2, &format!("nitpicker-engine {PASS}: {reason}"))
}

pub fn listed_in(file: &str) -> Vec<String> {
    let text = crate::cli::args::read(file);
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\\', "/"))
        .collect()
}

fn lowered((files, hand_backs): (Vec<(String, Vec<facts::Declared>)>, Vec<Value>)) -> (Vec<FileState>, Vec<Value>) {
    let states = files
        .into_iter()
        .map(|(file, declared)| FileState {
            file,
            owners: declared.into_iter().map(paths::owner).collect(),
        })
        .collect();
    (states, hand_backs)
}

fn per_file(project: &Path, language: &str, names: &[String]) -> (Vec<FileState>, Vec<Value>) {
    let reader = match language {
        "java" => read_java,
        "rust" => read_rust,
        _ => read_typescript,
    };
    let read: Vec<Result<FileState, Value>> = names.par_iter().map(|name| reader(project, name)).collect();
    let (mut states, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(state) => states.push(state),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    (states, hand_backs)
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut project, mut files, mut language) = (None, None, None, None);
    let (mut probed, mut whole) = (false, false);
    let (mut published, mut other) = (Vec::new(), Vec::new());
    let mut options = crate::engine::Options::default();
    let mut skipped = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            "--findings" => probed = true,
            "--whole-project" => whole = true,
            "--skipped-checks" => skipped = true,
            "--published" => published = listed_in(&arguments.value("--published")),
            "--other" => other = listed_in(&arguments.value("--other")),
            "--language" => language = Some(arguments.value("--language")),
            _ if crate::java::settings::argument(&mut arguments, &argument, &mut options) => {}
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let language = arguments.required(language, "--language");
    if !LANGUAGES.contains(&language.as_str()) {
        usage(&format!("--language must be one of {}", LANGUAGES.join(", ")));
    }
    let project = std::path::absolute(&project).unwrap_or_else(|problem| usage(&format!("{project}: {problem}")));
    let names = listed_in(&list);
    if !whole && !(published.is_empty() && other.is_empty()) {
        usage("--other and --published need --whole-project");
    }
    if skipped && !(whole && language == "java") {
        usage("--skipped-checks needs --whole-project and --language java");
    }
    let mut checked = None;
    let (states, hand_backs) = if whole && language == "rust" {
        let request = rust::project::Request {
            project: &project,
            files: names,
            published,
            other,
        };
        let parse = |relative: &str| parsed_tree(&project, relative, &crate::rust::Rust);
        lowered(rust::project::read(&request, parse, PASS))
    } else if whole && language == "typescript" {
        let request = typescript::project::Request {
            project: &project,
            files: names,
            published,
            other,
        };
        lowered(typescript::project::read(&request))
    } else if whole {
        let request = java::project::Request {
            project: &project,
            files: names,
            published,
            other,
            options,
        };
        let read = lowered(java::project::read(&request));
        checked = skipped.then(|| skipped_checks(&read.0, request));
        read
    } else {
        per_file(&project, &language, &names)
    };
    let body = if let Some(found) = checked {
        json!({ "findings": found })
    } else if probed {
        json!({ "findings": findings(&states) })
    } else {
        json!({ "language": language, "files": states })
    };
    let output = report::facts(PASS, hand_backs, body);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
