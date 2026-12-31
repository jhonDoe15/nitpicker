//! `java-design-facts --out <file> --project <dir> --files <list>`: the design facts of the modules, types and
//! callables, from the tree-sitter tree. The list holds one project-relative path per line. The output is the header
//! every engine output starts with, then `modules`, `types` and `callables`. A file the grammar rejects,
//! or that the engine fails to read or lower, is handed back and the facts are of the others. Exit status 3 (reason on
//! stderr) means the engine could not put the project together.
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
    let (mut names, mut sources, mut hand_backs) = (Vec::new(), Vec::new(), Vec::new());
    for name in crate::cli::args::listed_files(&files) {
        match crate::engine::guard::file(PASS, &name, || source(&root.join(&name))).and_then(|read| read) {
            Ok(source) => {
                names.push(name);
                sources.push(source);
            }
            Err(reason) => hand_backs.push(left(&name, &reason)),
        }
    }
    let facts = loop {
        let read = crate::engine::guard::file(PASS, "the project", || facts(&root, &names, &sources))
            .unwrap_or_else(|reason| give_up(&format!("the project: {reason}")));
        match read {
            Ok(facts) => break facts,
            Err((at, reason)) => {
                hand_backs.push(left(&names.remove(at), &reason));
                sources.remove(at);
            }
        }
    };
    let output = report::facts(PASS, hand_backs, facts);
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}

fn left(file: &str, reason: &str) -> Value {
    report::fact_hand_back(file, report::Reason::Unparsed, Some(reason))
}

/// Reads the types of every file, then writes what each of them and of their methods is. Gives the place and reason
/// of a file the engine fails on instead.
fn facts(root: &Path, names: &[String], sources: &[SourceFile]) -> Result<Value, (usize, String)> {
    let mut units = Vec::new();
    for (at, relative) in names.iter().enumerate() {
        let unit = crate::engine::guard::file(PASS, relative, || model::read_unit(&sources[at], relative));
        units.push(unit.map_err(|reason| (at, reason))?);
    }
    let mut project = Project {
        ast: ast::Ast::new(sources),
        units,
        types: Vec::new(),
        by_fqn: HashMap::new(),
        calls: RefCell::default(),
        tables: RefCell::default(),
    };
    for (unit, relative) in names.iter().enumerate() {
        crate::engine::guard::file(PASS, relative, || {
            for tree in ast::lower_unit(&mut project.ast, unit) {
                register(&mut project, unit, tree, None);
            }
        })
        .map_err(|reason| (unit, reason))?;
    }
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
    Ok(json!({ "modules": modules.collect::<Vec<_>>(), "types": types, "callables": callables }))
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

fn source(path: &std::path::PathBuf) -> Result<SourceFile, String> {
    let mut file = crate::engine::runner::parse(path, &Java).ok_or("cannot read or parse")?;
    if Java.broken(&file) {
        read_as_java_25(&mut file);
    }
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

fn read_as_java_25(file: &mut SourceFile) {
    let Some(text) = crate::java::grammar::masked_java_25(&file.text) else {
        return;
    };
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&Java.grammar()).expect("grammar");
    if let Some(tree) = parser.parse(&text, None) {
        file.names = Java.names(&file.text, &tree);
        file.tree = tree;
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
