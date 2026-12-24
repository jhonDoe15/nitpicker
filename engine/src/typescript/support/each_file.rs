//! Runs a check over the source files of a project, where a file may be judged by what it imports.
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{take_unread, with_side_parsed};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Check {
    /// The check looks at files with this path.
    pub considered: fn(&str) -> bool,
    /// The text holds something to look at, so the file is worth parsing.
    pub concerned: fn(&str) -> bool,
    /// The messages, by where they start, unless there are too many components to read.
    pub found: fn(&ParsedFile) -> Option<BTreeMap<u32, String>>,
}

pub fn has_extension(relative: &str, known: &[&str]) -> bool {
    let extension = Path::new(relative).extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| known.contains(&extension))
}

fn findings(command: &str, relative: &str, parsed: &ParsedFile, check: &Check) -> Option<Vec<Value>> {
    let rows = (check.found)(parsed)?.into_iter().map(|(start, message)| {
        let column = parsed.lines.column_utf16(parsed.text, start) as usize + 1;
        let at = (parsed.lines.line(start) as usize, column);
        report::finding(relative, command, at, None, &message, Map::new())
    });
    Some(rows.collect())
}

fn read(command: &'static str, project: &Path, relative: &str, check: &Check) -> Result<Vec<Value>, Value> {
    let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
    if !crate::context::command::inside(relative) {
        return Err(lost("outside the project"));
    }
    let path = project.join(relative).to_string_lossy().into_owned();
    let Some(text) = read_text(Path::new(&path)) else { return Err(lost("cannot read")) };
    if is_generated(&text) || !(check.concerned)(&text) {
        return Ok(Vec::new());
    }
    take_unread();
    let found = crate::engine::guard::file(command, relative, || {
        with_side_parsed(&path, &text, |parsed| findings(command, relative, parsed, check))
    });
    let found = found.and_then(|found| found.ok_or_else(|| "cannot parse".to_string()));
    let found = found
        .and_then(|found| found.ok_or_else(|| "too many components to read".to_string()))
        .map_err(|why| lost(&why));
    match take_unread() {
        Some(missing) if found.as_ref().is_ok_and(Vec::is_empty) => Err(lost(&format!("cannot read {missing}"))),
        _ => found,
    }
}

/// `--out <file> --project <folder> --files <list>`.
pub struct Request {
    pub out: String,
    pub project: PathBuf,
    /// The listed files the check considers, in order.
    pub names: Vec<String>,
}

impl Request {
    pub fn read(command: &'static str, args: &[String], considered: impl Fn(&str) -> bool) -> Request {
        let mut arguments = crate::cli::Args::new(command, args);
        let (mut out, mut project, mut files) = (None, None, None);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--out" => out = Some(arguments.value("--out")),
                "--project" => project = Some(arguments.value("--project")),
                "--files" => files = Some(arguments.value("--files")),
                _ => arguments.unknown(&argument),
            }
        }
        let out = arguments.required(out, "--out");
        let project = arguments.required(project, "--project");
        let list = arguments.required(files, "--files");
        let listed = crate::cli::args::read(&list);
        let names = listed.lines().map(|line| line.trim().replace('\\', "/"));
        let mut names: Vec<String> = names.filter(|name| considered(name)).collect();
        names.sort();
        names.dedup();
        Request { out, project: std::path::absolute(&project).unwrap_or_else(|_| project.clone().into()), names }
    }
}

/// Answers `<command>` for a check that reads one file at a time.
pub fn each_file(command: &'static str, args: &[String], check: Check) {
    let request = Request::read(command, args, |name| (check.considered)(name) && !is_test(name));
    let read: Vec<_> = request.names.par_iter().map(|name| read(command, &request.project, name, &check)).collect();
    let (mut findings, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(found) => findings.extend(found),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    let output = report::facts(command, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&request.out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
