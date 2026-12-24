//! `new-member-hits-default`: a change adds a member to an enum or a union, and a switch that named every earlier
//! member sends it to its `default`. Neither the compiler nor an exhaustiveness check says so, because there is one.
mod compare;
mod java;
mod model;
mod over;
mod typescript;

use crate::cli::args;
use crate::engine::report::{self, Reason};
use crate::stated::facts::{is_generated, is_test};
use compare::{Finding, findings};
use model::Read;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const PASS: &str = "new-members";
const RULE: &str = "new-member-hits-default";
const EXTENSIONS: [&str; 5] = [".java", ".ts", ".tsx", ".mts", ".cts"];

type Files = Vec<(String, String)>;

fn tree(root: &Path, list: &str) -> Files {
    let listed = args::lines(list);
    let considered = listed.iter().map(|line| line.trim().replace('\\', "/")).filter(|name| {
        let source = EXTENSIONS.iter().any(|ending| name.ends_with(ending)) && !name.contains(".d.");
        source && !is_test(name) && crate::context::command::inside(name)
    });
    let names: Vec<String> = considered.collect();
    let read = names.into_par_iter().filter_map(|name| {
        let text = crate::engine::source::read_text(&root.join(&name))?;
        Some((name, text))
    });
    read.collect()
}

fn read(root: &Path, (name, text): &(String, String)) -> Result<Read, Value> {
    let path = root.join(name);
    let read = crate::engine::guard::file(PASS, name, || match name.ends_with(".java") {
        true => java::read(name, text),
        false => typescript::read(&path.to_string_lossy(), name, text),
    });
    let lost = |why: &str| report::fact_hand_back(name, Reason::Unparsed, Some(why));
    read.map_err(|why| lost(&why))?.ok_or_else(|| lost("cannot parse"))
}

/// A file without any of these declares nothing, passes nothing on and has no switch.
const HOLDS: [&str; 7] = ["enum ", "type ", "class ", "interface ", "record ", "switch", "export "];

fn declares(text: &str) -> bool {
    text.contains("enum ") || text.contains("type ")
}

/// Reads the files that may declare a set or switch over one.
fn all(root: &Path, files: &[(String, String)], hand_backs: &mut Vec<Value>) -> Read {
    let wanted: Vec<_> = files
        .par_iter()
        .filter(|(_, text)| HOLDS.iter().any(|word| text.contains(word)))
        .map(|file| (read(root, file), is_generated(&file.1)))
        .collect();
    let mut whole = Read::default();
    for (read, generated) in wanted {
        match read {
            Ok(read) => {
                whole.sets.extend(read.sets);
                whole.fields.extend(read.fields);
                whole.names.extend(read.names);
                whole.switches.extend(read.switches.into_iter().filter(|_| !generated));
            }
            Err(lost) => hand_backs.push(lost),
        }
    }
    whole
}

/// A set that both sides declare in a file that the change touches.
fn touches_a_set(base: &Files, head: &Files) -> bool {
    let old: HashMap<&str, &str> = base.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    head.iter().any(|(name, text)| old.get(name.as_str()).is_some_and(|old| old != text) && declares(text))
}

fn message(finding: &Finding) -> String {
    let added = finding.added.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
    let (name, java) = (&finding.added[0], finding.switch.file.ends_with(".java"));
    let case = match &finding.switch.owner {
        _ if java => format!("case {name}"),
        Some(owner) => format!("case {owner}.{name}"),
        None => format!("case '{name}'"),
    };
    let reject = if java { "throw" } else { "call an `assertNever` helper" };
    format!(
        "This change adds {added} to `{}`, and this switch, which names every earlier member, sends it to its \
         `default` without a word. Add a `{case}`, also when the default is right for it (`{case}: default:`), and let \
         the default {reject} so that the next member is noticed.",
        finding.set
    )
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(PASS, args);
    let (mut out, mut root, mut files, mut base, mut base_files) = (None, None, None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--root" => root = Some(arguments.value("--root")),
            "--files" => files = Some(arguments.value("--files")),
            "--base" => base = Some(arguments.value("--base")),
            "--base-files" => base_files = Some(arguments.value("--base-files")),
            _ => arguments.unknown(&argument),
        }
    }
    let root = over::absolute(&arguments.required(root, "--root"));
    let files = arguments.required(files, "--files");
    let base = PathBuf::from(arguments.required(base, "--base"));
    let base_files = arguments.required(base_files, "--base-files");
    let (old, new) = (tree(&base, &base_files), tree(&root, &files));
    let mut hand_backs = Vec::new();
    let found = match touches_a_set(&old, &new) {
        true => {
            let before = all(&base, &old, &mut Vec::new());
            findings(&before, &all(&root, &new, &mut hand_backs), &root)
        }
        false => Vec::new(),
    };
    let rows: Vec<Value> = found
        .iter()
        .map(|one| {
            let place = (one.switch.line, one.switch.column);
            report::finding(&one.switch.file, RULE, place, None, &message(one), Map::new())
        })
        .collect();
    let output = report::facts(PASS, hand_backs, json!({ "findings": rows }));
    let text = serde_json::to_string(&output).expect("json");
    match out {
        Some(out) => args::write(&out, &format!("{text}\n")),
        None => println!("{text}"),
    }
}
