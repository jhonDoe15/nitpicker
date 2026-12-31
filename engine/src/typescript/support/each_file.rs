//! Runs a check over the source files of a project, where a file may be judged by what it imports.
use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::resolve::{take_unread, with_side_parsed};
use crate::typescript::{EXTENSIONS, ParsedFile};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// What a finding says, and what else is known about it.
pub struct Told {
    pub message: String,
    pub data: Map<String, Value>,
}

impl From<String> for Told {
    fn from(message: String) -> Told {
        Told {
            message,
            data: Map::new(),
        }
    }
}

pub struct Check<M> {
    /// The check looks at files with this path.
    pub considered: fn(&str) -> bool,
    /// The text holds something to look at, so the file is worth parsing.
    pub concerned: fn(&str) -> bool,
    /// The messages, by where they start, unless there are too many components to read.
    pub found: fn(&ParsedFile) -> Option<BTreeMap<u32, M>>,
}

const SUPPORT: &[&str] = &[
    "e2e",
    "e2e-tests",
    "playwright",
    "cypress",
    "test-support",
    "testing",
    "__mocks__",
    "mocks",
    "fixtures",
    "stories",
    "examples",
];

pub fn is_own_code(name: &str) -> bool {
    let is_support = [".d.ts", ".e2e-", ".e2e.", ".stories.", ".mock.", ".min."]
        .iter()
        .any(|sign| name.contains(sign))
        || name.split('/').any(|folder| SUPPORT.contains(&folder));
    has_extension(name, EXTENSIONS) && !is_test(name) && !is_support
}

pub fn has_extension(relative: &str, known: &[&str]) -> bool {
    let extension = Path::new(relative).extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| known.contains(&extension))
}

fn findings<M: Into<Told>>(command: &str, relative: &str, parsed: &ParsedFile, check: &Check<M>) -> Option<Vec<Value>> {
    let rows = (check.found)(parsed)?.into_iter().map(|(start, message)| {
        let column = parsed.lines.column_utf16(parsed.text, start) as usize + 1;
        let at = (parsed.lines.line(start) as usize, column);
        let Told { message, data } = message.into();
        report::finding(relative, command, at, None, &message, data)
    });
    Some(rows.collect())
}

fn read<M: Into<Told>>(
    command: &'static str,
    project: &Path,
    relative: &str,
    check: &Check<M>,
) -> Result<Vec<Value>, Value> {
    let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
    if !crate::context::command::inside(relative) {
        return Err(lost("outside the project"));
    }
    let path = project.join(relative).to_string_lossy().into_owned();
    let Some(text) = read_text(Path::new(&path)) else {
        return Err(lost("cannot read"));
    };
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

/// Answers `<command>` for a check that reads one file at a time.
pub fn each_file<M: Into<Told>>(command: &'static str, args: &[String], check: Check<M>) {
    let ListedProject { out, project, names } =
        ListedProject::read(command, args, |name| (check.considered)(name) && !is_test(name));
    let read: Vec<_> = names
        .par_iter()
        .map(|name| read(command, &project, name, &check))
        .collect();
    let (mut findings, mut hand_backs) = (Vec::new(), Vec::new());
    for result in read {
        match result {
            Ok(found) => findings.extend(found),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    let output = report::facts(command, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
