//! Runs the examples of one language's rules through the passes a project's files go through.
use super::super::rule::Rule;
use super::{Example, Row};
use crate::typescript::rules::typed::types::Types;
use std::path::{Path, PathBuf};

/// The compiler's project for the typed examples: every TypeScript example, each a module of its own.
const EXAMPLES_PROJECT: &str = r#"{"compilerOptions":{"strict":true,"target":"es2022","module":"esnext","moduleDetection":"force","lib":["es2022","dom"],"noEmit":true,"skipLibCheck":true},"include":["**/*.ts","**/*.tsx"]}"#;

pub fn rows_of_typescript(
    examples: &[&Example],
    rules: Vec<Rule>,
    compiler: Option<&Path>,
    scratch: &Path,
) -> Result<Vec<Row>, Vec<String>> {
    if examples.is_empty() {
        return Ok(Vec::new());
    }
    let typed = rules.iter().any(Rule::needs_types);
    super::super::typescript::activate(rules);
    let compiler = compiler.filter(|_| typed);
    let types = compiler.map(|compiler| open_project(compiler, scratch)).transpose()?;
    let listed: Vec<_> = examples
        .iter()
        .map(|example| {
            let path = example.path.display().to_string();
            crate::typescript::rules::Listed {
                display: path.clone(),
                path,
                settings: Vec::new(),
            }
        })
        .collect();
    let selection = crate::typescript::rules::selected(Some(&[]));
    let found = crate::typescript::rules::lint_files(&listed, &selection, types);
    Ok(found
        .into_iter()
        .map(|reported| {
            (
                reported.finding.file,
                reported.finding.rule,
                reported.finding.line,
                reported.finding.column,
                reported.finding.message,
            )
        })
        .collect())
}

/// The compiler with the examples' folder open as a project.
fn open_project(compiler: &Path, scratch: &Path) -> Result<Types, Vec<String>> {
    let project = scratch.join("tsconfig.json");
    std::fs::write(&project, EXAMPLES_PROJECT).map_err(|error| vec![format!("{}: {error}", project.display())])?;
    Types::open(compiler, &project.display().to_string())
        .map_err(|reason| vec![format!("the TypeScript 7 compiler did not open the examples: {reason}")])
}

pub fn rows_of_java(examples: &[&Example], rules: Vec<Rule>) -> Vec<Row> {
    if examples.is_empty() {
        return Vec::new();
    }
    let mut options = crate::engine::Options {
        request: crate::engine::request::Request::from_settings(),
        ..crate::engine::Options::default()
    };
    options.request.custom_java = Some(super::super::java::activate(rules, None));
    let files: Vec<PathBuf> = examples.iter().map(|example| example.path.clone()).collect();
    let result = crate::engine::runner::run(&files, &crate::java::Java, Some(&[]), 0, &options);
    let broken = result.broken_files.into_iter().map(|file| {
        (
            file,
            "!parse".to_string(),
            0,
            0,
            "the Java grammar cannot read it".to_string(),
        )
    });
    result
        .findings
        .into_iter()
        .map(|found| (found.file, found.rule, found.line, found.column, found.message))
        .chain(broken)
        .collect()
}

pub fn rows_of_rust(examples: &[&Example], rules: Vec<Rule>) -> Vec<Row> {
    if examples.is_empty() {
        return Vec::new();
    }
    super::super::rust::activate(rules);
    let files: Vec<PathBuf> = examples.iter().map(|example| example.path.clone()).collect();
    let result = crate::engine::runner::run(&files, &crate::rust::Rust, None, 0, &crate::engine::Options::default());
    let broken = result.broken_files.into_iter().map(|file| {
        (
            file,
            "!parse".to_string(),
            0,
            0,
            "the Rust grammar cannot read it".to_string(),
        )
    });
    result
        .findings
        .into_iter()
        .map(|found| (found.file, found.rule, found.line, found.column, found.message))
        .chain(broken)
        .collect()
}

pub fn rows_of_python(examples: &[&Example], rules: &[Rule]) -> Vec<Row> {
    let compiled: Vec<_> = rules.iter().map(super::super::rust::compile).collect();
    let mut rows = Vec::new();
    for example in examples {
        let path = example.path.display().to_string();
        let text = crate::cli::args::read(&path);
        match crate::python::tree::parse(&text) {
            Ok(tree) => {
                let subject = super::super::rust::Subject {
                    tree: &tree,
                    text: &text,
                    path: &path,
                };
                rows.extend(
                    super::super::rust::python(&subject, &compiled)
                        .into_iter()
                        .map(|found| (found.file, found.rule, found.line, found.column, found.message)),
                );
            }
            Err(error) => rows.push((path, "!parse".to_string(), 0, 0, error)),
        }
    }
    rows
}
