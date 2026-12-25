mod blocks;
mod defaults;
pub mod facts;
mod formats;
mod hooks;
mod libraries;
mod lists;
mod provided;
pub mod settings;
mod shapes;
mod trees;
mod typescript;

use crate::engine::finding::Finding;
use crate::engine::report::{self, Reason};
use facts::{Family, Stated};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::path::Path;

const COMMAND: &str = "stated-values";
const RULES: &[&str] = &[
    blocks::RULE,
    formats::RULE,
    lists::RULE,
    libraries::RULE,
    shapes::RULE,
    defaults::RULE,
    hooks::RULE,
    provided::RULE,
    settings::RULE,
];

fn finding(file: &str, (line, column): (usize, usize), rule: &str, subject: String, message: String) -> Finding {
    Finding {
        file: file.to_string(),
        line,
        column,
        rule: rule.to_string(),
        message,
        symbol: Some(subject),
        priority: None,
        arguments: None,
        end: None,
    }
}

fn read(project: &Path, relative: &str, listing: bool) -> Result<Option<Stated>, Value> {
    let Some(family) = facts::family(relative).filter(|_| !facts::is_test(relative)) else {
        return Ok(None);
    };
    let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
    if !crate::context::command::inside(relative) {
        return Err(lost("outside the project"));
    }
    let path = project.join(relative);
    let Some(text) = crate::engine::source::read_text(&path) else {
        return Err(lost("cannot read"));
    };
    if facts::is_generated(&text) {
        return Ok(None);
    }
    let mut stated = Stated::new(relative, family, facts::package_of(project, relative));
    let parsed = crate::engine::guard::file(COMMAND, relative, || match family {
        Family::Script => typescript::read(relative, &text, listing, &mut stated),
        Family::Java => read_tree(&path, &crate::java::Java, false, listing, &mut stated),
        Family::Rust => read_tree(&path, &crate::rust::Rust, true, false, &mut stated),
    });
    match parsed.and_then(|read| read) {
        Ok(()) => {
            if !stated.shapes.types.is_empty() {
                stated.shapes.exact = shapes::exact_optional(project, relative);
            }
            Ok(Some(stated))
        }
        Err(reason) => Err(lost(&reason)),
    }
}

fn read_tree(
    path: &Path,
    language: &dyn crate::engine::Language,
    rust: bool,
    listing: bool,
    stated: &mut Stated,
) -> Result<(), String> {
    let file = crate::engine::runner::parse(&path.to_path_buf(), language).ok_or("cannot parse")?;
    if file.tree.root_node().has_error() || !crate::engine::guard::within_limit(&file.tree) {
        return Err("syntax error or too deep".to_string());
    }
    trees::read(&file, rust, stated);
    if !rust {
        defaults::java::read(&file, stated);
        provided::java::read(&file, stated);
    }
    if listing {
        stated.written = blocks::java(&file);
    }
    Ok(())
}

fn usage(reason: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine {COMMAND}: {reason}"))
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(COMMAND, args);
    let (mut out, mut project, mut files, mut rules) = (None, None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            "--rules" => rules = Some(arguments.value("--rules")),
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let rules: Vec<String> = rules.map_or_else(
        || RULES.iter().map(|rule| (*rule).to_string()).collect(),
        |named| named.split(',').map(str::to_string).collect(),
    );
    if let Some(unknown) = rules.iter().find(|rule| !RULES.contains(&rule.as_str())) {
        usage(&format!("unknown rule {unknown}; --rules takes {}", RULES.join(", ")));
    }
    let listed = crate::cli::args::read(&list);
    let mut names: Vec<String> = listed
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replace('\\', "/"))
        .collect();
    names.sort();
    names.dedup();
    let listing = rules.iter().any(|rule| rule == blocks::RULE);
    let read: Vec<_> = names
        .par_iter()
        .map(|name| read(Path::new(&project), name, listing))
        .collect();
    let (mut stated, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(file) => stated.extend(file),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    let mut found = Vec::new();
    if listing {
        found.extend(blocks::findings(
            Path::new(&project),
            &stated,
            &hooks::reported(&stated),
        ));
    }
    if rules.iter().any(|rule| rule == formats::RULE) {
        found.extend(formats::findings(&stated));
    }
    if rules.iter().any(|rule| rule == lists::RULE) {
        found.extend(lists::findings(&stated));
    }
    if rules.iter().any(|rule| rule == libraries::RULE) {
        found.extend(libraries::findings(&stated));
    }
    if rules.iter().any(|rule| rule == shapes::RULE) {
        found.extend(shapes::findings(&stated));
    }
    if rules.iter().any(|rule| rule == defaults::RULE) {
        found.extend(defaults::findings(&stated));
    }
    if rules.iter().any(|rule| rule == hooks::RULE) {
        found.extend(hooks::findings(&stated));
    }
    if rules.iter().any(|rule| rule == settings::RULE) {
        found.extend(settings::findings(Path::new(&project), &names));
    }
    if rules.iter().any(|rule| rule == provided::RULE) {
        found.extend(provided::findings(Path::new(&project), &stated));
    }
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
