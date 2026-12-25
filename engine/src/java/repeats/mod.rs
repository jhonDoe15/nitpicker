mod conditions;
mod conversions;

use crate::engine::report::{self, Reason};
use crate::engine::source::{ParentTable, SourceFile, walk};
use crate::engine::{Language, Options};
use crate::java::types::index::simple_name;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, enclosing_types};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const COMMAND: &str = "java-repeats";

pub struct Unit {
    pub relative: String,
    pub file: SourceFile,
    pub generated: bool,
}

pub struct Run {
    pub project: JavaProject,
    pub units: Vec<Unit>,
    pub declared: HashMap<String, bool>,
    pub constants: HashSet<String>,
}

impl Run {
    pub fn checked(&self) -> impl ParallelIterator<Item = &Unit> {
        self.units
            .par_iter()
            .filter(|unit| !unit.generated && !crate::stated::facts::is_test(&unit.relative))
    }

    pub fn usable(&self, name: &str) -> bool {
        self.declared.get(name) == Some(&true)
    }
}

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {COMMAND}: {reason}"))
}

fn unit(project: &Path, options: &Options, relative: &str) -> Option<Unit> {
    let java = crate::java::Java;
    let file = crate::engine::runner::parse_in(&project.join(relative), &java, options.encoding)
        .filter(|file| crate::engine::guard::within_limit(&file.tree))
        .filter(|file| !java.broken(file))?;
    let generated = crate::stated::facts::is_generated(&file.text) || marked_generated(&file.text);
    Some(Unit {
        relative: relative.to_string(),
        file,
        generated,
    })
}

fn marked_generated(text: &str) -> bool {
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix('@'))
        .any(|rest| {
            let name = rest
                .split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_'))
                .next()
                .unwrap_or_default();
            simple_name(name) == "Generated"
        })
}

fn unshared(units: &[Unit]) -> HashMap<String, bool> {
    let mut declared: HashMap<String, bool> = HashMap::new();
    for unit in units {
        for name in FileScope::of(&unit.file).names.into_values() {
            let usable = !unit.generated && !declared.contains_key(&name);
            declared.insert(name, usable);
        }
    }
    declared
}

fn constants(units: &[Unit]) -> HashSet<String> {
    let mut found = HashSet::new();
    for unit in units {
        let _parents = ParentTable::of(unit.file.tree.root_node());
        let scope = FileScope::of(&unit.file);
        walk(unit.file.tree.root_node(), |node| {
            let name = node
                .child_by_field_name("name")
                .filter(|_| node.kind() == "enum_constant");
            let owner = name.and_then(|_| enclosing_types(&scope, node).into_iter().next());
            if let (Some(name), Some(owner)) = (name, owner) {
                found.insert(format!("{owner}.{}", unit.file.text_of(name)));
            }
        });
    }
    found
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(COMMAND, args);
    let (mut out, mut project, mut files) = (None, None, None);
    let mut options = Options::default();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            _ if crate::java::settings::argument(&mut arguments, &argument, &mut options) => {}
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let listed = crate::cli::args::read(&arguments.required(files, "--files"));
    let mut names: Vec<String> = listed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\\', "/"))
        .collect();
    names.retain(|name| name.ends_with(".java"));
    names.sort();
    names.dedup();
    if let Some(outside) = names.iter().find(|name| !crate::context::command::inside(name)) {
        usage(&format!("{outside} is outside the project"));
    }
    let root = Path::new(&project);
    let read: Vec<Result<Unit, String>> = names
        .par_iter()
        .map(|name| {
            let parsed = crate::engine::guard::file(COMMAND, name, || unit(root, &options, name));
            parsed.ok().flatten().ok_or_else(|| name.clone())
        })
        .collect();
    let (mut units, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(unit) => units.push(unit),
            Err(name) => hand_backs.push(report::fact_hand_back(&name, Reason::Unparsed, None)),
        }
    }
    let parsed: Vec<SourceFile> = units.iter().map(|unit| unit.file.clone()).collect();
    let project = crate::java::types::project::build(&parsed, &options);
    let (declared, constants) = (unshared(&units), constants(&units));
    let run = Run {
        project,
        units,
        declared,
        constants,
    };
    let mut found = conditions::run(&run);
    found.extend(conversions::run(&run));
    found.sort();
    let findings: Vec<Value> = found
        .iter()
        .map(|it| {
            let data = Map::from_iter([("subject".to_string(), json!(it.symbol))]);
            report::finding(&it.file, &it.rule, (it.line, it.column), None, &it.message, data)
        })
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
