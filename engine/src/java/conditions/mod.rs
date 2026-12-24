mod atoms;

use crate::engine::finding::Finding;
use crate::engine::report::{self, Reason};
use crate::engine::source::{ParentTable, SourceFile, walk};
use crate::engine::{Language, Options};
use crate::java::types::index::simple_name;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::FileScope;
use crate::java::types::scope::{Resolver, enclosing_types};
use atoms::{Atom, Home, Reach, Reader};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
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
    negated: bool,
    home: Option<Home>,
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
    Some(Unit { relative: relative.to_string(), file, generated })
}

fn marked_generated(text: &str) -> bool {
    text.lines().filter_map(|line| line.trim_start().strip_prefix('@')).any(|rest| {
        let name = rest.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')).next().unwrap_or_default();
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

fn advice(site: &Site, subject: &str, homes: &[(&Site, &Home)]) -> String {
    let package = |file: &str| file.rsplit_once('/').map(|(folder, _)| folder.to_string());
    let reached = homes.iter().find(|(held, home)| match home.reach {
        Reach::Everywhere => true,
        Reach::Package => package(&held.file) == package(&site.file),
        Reach::Nowhere => false,
    });
    let type_name = simple_name(subject);
    match reached {
        Some((held, home)) if home.negated == site.negated => {
            format!("`{type_name}.{}()` in {} already decides it; call that", home.method, held.file)
        }
        Some((held, home)) => {
            format!("`{type_name}.{}()` in {} decides the opposite; call it with `!`", home.method, held.file)
        }
        None => match homes.first() {
            Some((held, home)) => format!(
                "`{type_name}.{}()` in {} answers it but cannot be called from here; make it reachable and call it",
                home.method, held.file
            ),
            None => format!("Give `{type_name}` one method that answers it and call that"),
        },
    }
}

type Key = (String, Vec<Atom>);

fn constants(units: &[Unit]) -> HashSet<String> {
    let mut found = HashSet::new();
    for unit in units {
        let _parents = ParentTable::of(unit.file.tree.root_node());
        let scope = FileScope::of(&unit.file);
        walk(unit.file.tree.root_node(), |node| {
            let name = node.child_by_field_name("name").filter(|_| node.kind() == "enum_constant");
            let owner = name.and_then(|_| enclosing_types(&scope, node).into_iter().next());
            if let (Some(name), Some(owner)) = (name, owner) {
                found.insert(format!("{owner}.{}", unit.file.text_of(name)));
            }
        });
    }
    found
}

fn conditions(project: &JavaProject, constants: &HashSet<String>, unit: &Unit) -> Vec<(Key, Site)> {
    let _parents = ParentTable::of(unit.file.tree.root_node());
    let scope = FileScope::of(&unit.file);
    let resolver = Resolver::new(&project.index, &unit.file, &scope);
    let reader = Reader { project, file: &unit.file, scope: &scope, resolver, constants };
    let mut found = Vec::new();
    walk(unit.file.tree.root_node(), |node| {
        let Some(condition) = reader.condition(node) else { return };
        let start = condition.node.start_position();
        let line_start = condition.node.start_byte() - start.column;
        let column = unit.file.text[line_start..condition.node.start_byte()].chars().count() + 1;
        let written = unit.file.text_of(condition.node).split_whitespace().collect::<Vec<_>>().join(" ");
        let (negated, home) = (condition.negated, condition.home);
        let site = Site { file: unit.relative.clone(), line: start.row + 1, column, written, negated, home };
        found.push(((condition.subject, condition.atoms), site));
    });
    found
}

fn findings(sites: BTreeMap<Key, Vec<Site>>) -> Vec<Finding> {
    let mut found = Vec::new();
    for ((subject, _), mut held) in sites {
        held.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
        let first = held.first().map(|site| site.file.clone());
        if held.iter().all(|site| Some(&site.file) == first.as_ref()) {
            continue;
        }
        let homes: Vec<(&Site, &Home)> =
            held.iter().filter_map(|site| site.home.as_ref().map(|home| (site, home))).collect();
        for site in held.iter().filter(|site| site.home.is_none()) {
            let others: Vec<String> = held
                .iter()
                .filter(|other| other.file != site.file)
                .take(3)
                .map(|other| format!("{}:{}", other.file, other.line))
                .collect();
            let type_name = simple_name(&subject);
            let advice = advice(site, &subject, &homes);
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
    let constants = constants(&units);
    let walked: Vec<Vec<(Key, Site)>> = units
        .par_iter()
        .filter(|unit| !unit.generated && !crate::stated::facts::is_test(&unit.relative))
        .map(|unit| {
            crate::engine::guard::file(COMMAND, &unit.relative, || conditions(&java, &constants, unit))
                .unwrap_or_default()
        })
        .collect();
    let declared = unshared(&units);
    let mut sites: BTreeMap<Key, Vec<Site>> = BTreeMap::new();
    for (key, site) in walked.into_iter().flatten() {
        if declared.get(&key.0) == Some(&true) {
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
