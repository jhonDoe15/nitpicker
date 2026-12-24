mod atoms;

use crate::engine::finding::Finding;
use crate::engine::report::{self, Reason};
use crate::engine::source::{ParentTable, SourceFile, walk};
use crate::engine::{Language, Options};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::FileScope;
use crate::java::types::scope::Resolver;
use atoms::{Atom, Reader};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;

const COMMAND: &str = "java-conditions";
const RULE: &str = "repeated-condition";

struct Unit {
    relative: String,
    file: SourceFile,
    generated: bool,
}

struct Site {
    file: String,
    line: usize,
    column: usize,
    written: String,
    method: Option<String>,
}

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {COMMAND}: {reason}"))
}

fn unit(project: &Path, options: &Options, relative: &str) -> Option<Unit> {
    let java = crate::java::Java;
    let file = crate::engine::runner::parse_in(&project.join(relative), &java, options.encoding)
        .filter(|file| crate::engine::guard::within_limit(&file.tree))
        .filter(|file| !java.broken(file))?;
    let generated = crate::stated::facts::is_generated(&file.text) || file.text.contains("@Generated");
    Some(Unit { relative: relative.to_string(), file, generated })
}

type Key = (String, Vec<Atom>);

fn conditions(project: &JavaProject, unit: &Unit) -> Vec<(Key, Site)> {
    let _parents = ParentTable::of(unit.file.tree.root_node());
    let scope = FileScope::of(&unit.file);
    let resolver = Resolver::new(&project.index, &unit.file, &scope);
    let reader = Reader { project, file: &unit.file, scope: &scope, resolver };
    let mut found = Vec::new();
    walk(unit.file.tree.root_node(), |node| {
        let Some(condition) = reader.condition(node) else { return };
        let start = condition.node.start_position();
        let line_start = condition.node.start_byte() - start.column;
        let column = unit.file.text[line_start..condition.node.start_byte()].chars().count() + 1;
        let written = unit.file.text_of(condition.node).split_whitespace().collect::<Vec<_>>().join(" ");
        let site = Site { file: unit.relative.clone(), line: start.row + 1, column, written, method: condition.method };
        found.push(((condition.subject, condition.atoms), site));
    });
    found
}

fn simple(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn findings(sites: BTreeMap<Key, Vec<Site>>) -> Vec<Finding> {
    let mut found = Vec::new();
    for ((subject, _), mut held) in sites {
        held.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
        let first = held.first().map(|site| site.file.clone());
        if held.iter().all(|site| Some(&site.file) == first.as_ref()) {
            continue;
        }
        let home = held.iter().find(|site| site.method.is_some()).map(|site| (site.file.clone(), site.method.clone()));
        for site in held.iter().filter(|site| site.method.is_none()) {
            let others: Vec<String> = held
                .iter()
                .filter(|other| other.file != site.file)
                .take(3)
                .map(|other| format!("{}:{}", other.file, other.line))
                .collect();
            let type_name = simple(&subject);
            let advice = match &home {
                Some((file, Some(method))) => {
                    format!("`{type_name}.{method}()` in {file} already decides it; call that")
                }
                _ => format!("Give `{type_name}` one method that answers it and call that"),
            };
            let message = format!(
                "`{}` decides the same thing about `{type_name}` as the condition at {}. {advice}, so a change \
                 reaches every copy.",
                site.written,
                others.join(", ")
            );
            found.push(Finding {
                file: site.file.clone(),
                line: site.line,
                column: site.column,
                rule: RULE.to_string(),
                message,
                symbol: Some(format!("{subject} {}", site.written)),
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
    found.sort();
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
    let mut names: Vec<String> =
        listed.lines().filter(|line| !line.trim().is_empty()).map(|line| line.replace('\\', "/")).collect();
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
    let java = crate::java::types::project::build(&parsed, &options);
    let walked: Vec<Vec<(Key, Site)>> = units
        .par_iter()
        .filter(|unit| !unit.generated && !crate::stated::facts::is_test(&unit.relative))
        .map(|unit| crate::engine::guard::file(COMMAND, &unit.relative, || conditions(&java, unit)).unwrap_or_default())
        .collect();
    let generated: std::collections::HashSet<&str> =
        units.iter().filter(|unit| unit.generated).map(|unit| unit.relative.as_str()).collect();
    let mut sites: BTreeMap<Key, Vec<Site>> = BTreeMap::new();
    for (key, site) in walked.into_iter().flatten() {
        let declared = java.sources.get(&key.0).map(String::as_str).unwrap_or_default();
        if !generated.iter().any(|file| declared.ends_with(file)) {
            sites.entry(key).or_default().push(site);
        }
    }
    let findings: Vec<Value> = findings(sites)
        .iter()
        .map(|it| {
            let data = Map::from_iter([("subject".to_string(), json!(it.symbol))]);
            report::finding(&it.file, &it.rule, (it.line, it.column), None, &it.message, data)
        })
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
