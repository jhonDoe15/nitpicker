mod asked;
pub mod facts;
mod java;
mod paths;
mod rust;
mod skipped_check;
mod typescript;

use crate::engine::finding::Finding;
use crate::engine::report::{self, Reason};
use crate::engine::source::SourceFile;
use crate::engine::{self, Language};
use asked::Asked;
pub use asked::listed_in;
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
    let mut asked = Asked::read(args);
    let mut checked = None;
    let (states, hand_backs) = match (asked.whole, asked.language.as_str()) {
        (true, "rust") => {
            let request = rust::project::Request {
                project: &asked.project,
                files: asked.files.clone(),
                published: asked.published.clone(),
                other: asked.other.clone(),
            };
            let parse = |relative: &str| parsed_tree(&asked.project, relative, &crate::rust::Rust);
            lowered(rust::project::read(&request, parse, PASS))
        }
        (true, "typescript") => lowered(typescript::project::read(&typescript::project::Request {
            project: &asked.project,
            files: asked.files.clone(),
            published: asked.published.clone(),
            other: asked.other.clone(),
        })),
        (true, _) => {
            let request = java::project::Request {
                options: std::mem::take(&mut asked.options),
                project: &asked.project,
                files: asked.files.clone(),
                published: asked.published.clone(),
                other: asked.other.clone(),
            };
            let read = lowered(java::project::read(&request));
            checked = asked.skipped_checks.then(|| skipped_checks(&read.0, request));
            read
        }
        (false, language) => per_file(&asked.project, language, &asked.files),
    };
    let body = if let Some(found) = checked {
        json!({ "findings": found })
    } else if asked.findings {
        json!({ "findings": findings(&states) })
    } else {
        json!({ "language": asked.language, "files": states })
    };
    let output = report::facts(PASS, hand_backs, body);
    crate::cli::args::write(
        &asked.out,
        &format!("{}\n", serde_json::to_string(&output).expect("json")),
    );
}
