use super::FileUnits;
use crate::engine::Language;
use crate::engine::report::{self, Reason};
use crate::java::Java;
use crate::rust::context::Listed;
use crate::rust::test_modules::TestModules;
use crate::typescript::context::Package;
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const PASS: &str = "context";
const LANGUAGES: &[&str] = &["java", "rust", "typescript"];

type Read = Result<Vec<FileUnits>, (Value, Option<String>)>;

fn declared_package(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("package "))
        .map_or_default(|rest| rest.split(';').next().unwrap_or(rest).split_whitespace().collect())
}

pub fn inside(relative: &str) -> bool {
    let path = std::path::Path::new(relative);
    !path.is_absolute()
        && !relative.starts_with('/')
        && path
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_) | std::path::Component::CurDir))
}

fn read_java(project: &std::path::Path, relative: &str) -> Read {
    let unparsed = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
    if !inside(relative) {
        return Err((unparsed("outside the project"), None));
    }
    let Some(file) = crate::engine::runner::parse(&project.join(relative), &Java) else {
        return Err((unparsed("cannot read"), None));
    };
    let lost = |detail: &str| Err((unparsed(detail), Some(declared_package(&file.text))));
    if crate::java::grammar::modules::unknown_import(&file) {
        return lost(crate::java::grammar::modules::UNKNOWN);
    }
    if Java.broken(&file) {
        return lost("syntax error");
    }
    if !crate::engine::guard::within_limit(&file.tree) {
        return lost(crate::engine::guard::TOO_DEEP);
    }
    match crate::engine::guard::file(PASS, relative, || crate::java::context::units::of(&file, relative)) {
        Ok(units) => Ok(vec![units]),
        Err(reason) => lost(&reason),
    }
}

pub struct Model {
    pub units: Vec<FileUnits>,
    pub hand_backs: Vec<Value>,
    pub incomplete: HashSet<String>,
}

fn java_model(project: &std::path::Path, names: &[String]) -> Model {
    let read: Vec<Read> = names.par_iter().map(|relative| read_java(project, relative)).collect();
    let mut model = Model {
        units: Vec::new(),
        hand_backs: Vec::new(),
        incomplete: HashSet::new(),
    };
    for result in read {
        match result {
            Ok(files) => model.units.extend(files),
            Err((hand_back, package)) => {
                model.hand_backs.push(hand_back);
                model.incomplete.extend(package);
            }
        }
    }
    model
}

fn rust_model(project: &std::path::Path, names: &[String]) -> Model {
    let listed: Vec<Listed> = names
        .iter()
        .map(|shown| Listed::new(project.join(shown), shown.clone()))
        .collect();
    crate::rust::context::model(&listed, &TestModules::of(&listed))
}

pub fn model(project: &std::path::Path, language: &str, names: &[String], packages: &[Package]) -> Model {
    match language {
        "typescript" => {
            let read = crate::typescript::context::read_all(project, names, &mut HashMap::new());
            crate::typescript::context::model(project, read, packages)
        }
        "rust" => rust_model(project, names),
        _ => java_model(project, names),
    }
}

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {PASS}: {reason}"))
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut project, mut files, mut language, mut packages) = (None, None, None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            "--language" => language = Some(arguments.value("--language")),
            "--packages" => packages = Some(arguments.value("--packages")),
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
    let names = crate::cli::args::listed_files(&list);
    let packages: Vec<Package> = packages.map_or_else(Vec::new, |file| {
        let request = crate::cli::args::read(&file);
        serde_json::from_str(&request).unwrap_or_else(|problem| usage(&format!("{file}: {problem}")))
    });
    let Model {
        units,
        hand_backs,
        incomplete,
    } = model(&project, &language, &names, &packages);
    let depth = super::depth::depths(&units, &incomplete);
    let output = report::facts(
        PASS,
        hand_backs,
        json!({ "language": language, "units": units, "depth": depth }),
    );
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
