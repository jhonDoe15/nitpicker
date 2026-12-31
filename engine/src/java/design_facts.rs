//! `java-design-facts --out <file> --project <dir> --files <list>`: the design facts of the modules, types and
//! callables, from the tree-sitter tree. The list holds one project-relative path per line. The output is the header
//! every engine output starts with, then `modules`, `types` and `callables`. Exit status 3 (reason on stderr) means
//! a file the grammar rejects, or one the engine could not read.
mod ast;
mod facts;
mod model;
mod resolve;
mod scan;

use crate::cli::args::{ProjectFiles, ProjectFlags};
use crate::engine::source::SourceFile;
use crate::engine::{Language, report};
use crate::java::Java;
use resolve::Project;
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const CANNOT_READ: i32 = 3;
const MAX_REPORTED_ERRORS: usize = 5;
const PASS: &str = "java-design-facts";

fn give_up(reason: &str) -> ! {
    crate::engine::stop::stop(CANNOT_READ, &format!("nitpicker-engine {PASS}: {reason}"))
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let mut flags = ProjectFlags::default();
    while let Some(argument) = arguments.next() {
        if !flags.take(&mut arguments, &argument) {
            arguments.unknown(&argument);
        }
    }
    let ProjectFiles { out, project, files } = flags.required(&arguments);
    let root = std::path::absolute(&project)
        .unwrap_or_else(|problem| give_up(&format!("cannot resolve {project}: {problem}")));
    let names = crate::cli::args::listed_files(&files);
    let sources = all_or_leave(&names, |_, relative| source(&root.join(relative)));
    let facts = crate::engine::guard::file(PASS, "the project", || facts(&root, &names, &sources))
        .unwrap_or_else(|reason| give_up(&format!("the project: {reason}")));
    let output = report::facts(PASS, Vec::new(), facts);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}

/// Reads the types of every file, then writes what each of them and of their methods is.
fn facts(root: &Path, names: &[String], sources: &[SourceFile]) -> Value {
    let units = all_or_leave(names, |at, relative| {
        crate::engine::guard::file(PASS, relative, || model::read_unit(&sources[at], relative))
    });
    let mut project = Project {
        ast: ast::Ast::new(sources),
        units,
        types: Vec::new(),
        by_fqn: HashMap::new(),
        calls: RefCell::default(),
        tables: RefCell::default(),
    };
    all_or_leave(names, |unit, relative| {
        crate::engine::guard::file(PASS, relative, || {
            for tree in ast::lower_unit(&mut project.ast, unit) {
                register(&mut project, unit, tree, None);
            }
        })
    });
    facts::prepare(&mut project, root);
    let (mut types, mut callables) = (Vec::new(), Vec::new());
    let mut starters = HashSet::new();
    for index in 0..project.types.len() {
        types.push(project.type_facts(index));
        for at in 0..project.types[index].methods.len() {
            callables.push(project.callable(model::MethodRef { owner: index, at }));
            let method = &project.types[index].methods[at];
            if method.tree.is_some() && facts::is_main(&project, method) {
                starters.insert(project.types[index].unit);
            }
        }
    }
    let modules = project.units.iter().enumerate().map(|(at, unit)| {
        let mut module = Map::new();
        module.insert("file".to_string(), json!(unit.file));
        module.insert("role".to_string(), json!("production"));
        if starters.contains(&at) {
            module.insert("entry".to_string(), json!(true));
        }
        Value::Object(module)
    });
    json!({ "modules": modules.collect::<Vec<_>>(), "types": types, "callables": callables })
}

/// A type, then its member types.
fn register(project: &mut Project, unit: usize, tree: ast::Id, outer: Option<usize>) {
    let info = model::read_type(
        &project.ast,
        &project.units[unit],
        unit,
        tree,
        outer.map(|outer| &project.types[outer]),
        outer.unwrap_or_default(),
    );
    let index = project.types.len();
    project.by_fqn.entry(info.fqn.clone()).or_default().push(index);
    if let Some(outer) = outer {
        project.types[outer].nested.insert(info.simple.clone(), index);
    }
    project.types.push(info);
    for member in project.ast.class(tree).members.clone() {
        if matches!(project.ast.kind(member), ast::Kind::Class(_)) {
            register(project, unit, member, Some(index));
        }
    }
}

/// What `read` gives for every file, or the end of the run with the reason of each file it fails on.
fn all_or_leave<Read, Reason: std::fmt::Display>(
    names: &[String],
    mut read: impl FnMut(usize, &str) -> Result<Read, Reason>,
) -> Vec<Read> {
    let (mut all, mut errors) = (Vec::new(), Vec::new());
    for (at, relative) in names.iter().enumerate() {
        match read(at, relative) {
            Ok(one) => all.push(one),
            Err(reason) => errors.push(format!("{relative}: {reason}")),
        }
    }
    if !errors.is_empty() {
        leave_with(&errors);
    }
    all
}

fn source(path: &std::path::PathBuf) -> Result<SourceFile, String> {
    let file = crate::engine::runner::parse(path, &Java).ok_or("cannot read or parse")?;
    if Java.broken(&file) {
        Err(match first_error_line(&file) {
            Some(line) => format!("syntax error at line {line}"),
            None => "syntax error".to_string(),
        })
    } else if !crate::engine::guard::within_limit(&file.tree) {
        Err(crate::engine::guard::TOO_DEEP.to_string())
    } else {
        Ok(file)
    }
}

fn first_error_line(file: &SourceFile) -> Option<usize> {
    let mut node = file.tree.root_node();
    while !node.is_error() && !node.is_missing() {
        node = crate::engine::source::children(node)
            .into_iter()
            .find(|child| child.has_error())?;
    }
    Some(node.start_position().row + 1)
}

fn leave_with(errors: &[String]) -> ! {
    let shown: Vec<&str> = errors.iter().take(MAX_REPORTED_ERRORS).map(String::as_str).collect();
    give_up(&format!("could not parse the sources:\n{}", shown.join("\n")))
}
