//! Runs a check over the source files of a project, where a file may be judged by what it imports.
use crate::cli::Args;
use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::resolve::{take_unread, with_side_parsed};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::{EXTENSIONS, ParsedFile};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::cell::OnceCell;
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

/// One parsed file, for every check that looks at it.
pub struct Opened<'p, 'a> {
    pub parsed: &'p ParsedFile<'a>,
    nodes: OnceCell<Nodes<'a>>,
}

impl<'a> Opened<'_, 'a> {
    /// The nodes of the file, built for the first check that asks and shared with the next ones.
    pub fn nodes(&self) -> &Nodes<'a> {
        self.nodes.get_or_init(|| Nodes::of(self.parsed.program))
    }
}

pub struct Check<M> {
    pub command: &'static str,
    /// The check looks at files with this path.
    pub considered: fn(&str) -> bool,
    /// The text holds something to look at, so the file is worth parsing.
    pub concerned: fn(&str) -> bool,
    /// The messages, by where they start, unless there are too many components to read.
    pub found: fn(&Opened) -> Option<BTreeMap<u32, M>>,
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

/// A check that reads one file at a time, whatever its messages are made of.
pub trait FileCheck: Sync {
    fn command(&self) -> &'static str;
    fn considers(&self, relative: &str) -> bool;
    fn concerns(&self, text: &str) -> bool;
    fn findings(&self, relative: &str, file: &Opened) -> Option<Vec<Value>>;
}

impl<M: Into<Told>> FileCheck for Check<M> {
    fn command(&self) -> &'static str {
        self.command
    }

    fn considers(&self, relative: &str) -> bool {
        (self.considered)(relative)
    }

    fn concerns(&self, text: &str) -> bool {
        (self.concerned)(text)
    }

    fn findings(&self, relative: &str, file: &Opened) -> Option<Vec<Value>> {
        let parsed = file.parsed;
        let rows = (self.found)(file)?.into_iter().map(|(start, message)| {
            let column = parsed.lines.column_utf16(parsed.text, start) as usize + 1;
            let at = (parsed.lines.line(start) as usize, column);
            let Told { message, data } = message.into();
            report::finding(relative, self.command, at, None, &message, data)
        });
        Some(rows.collect())
    }
}

/// The findings of one check in one file, or the line that hands the file back.
type Read = Result<Vec<Value>, Value>;

fn lost(relative: &str, detail: &str) -> Value {
    report::fact_hand_back(relative, Reason::Unparsed, Some(detail))
}

fn judged(check: &dyn FileCheck, relative: &str, file: &Opened) -> Read {
    take_unread();
    let found = crate::engine::guard::file(check.command(), relative, || check.findings(relative, file))
        .and_then(|found| found.ok_or_else(|| "too many components to read".to_string()))
        .map_err(|why| lost(relative, &why));
    match take_unread() {
        Some(missing) if found.as_ref().is_ok_and(Vec::is_empty) => {
            Err(lost(relative, &format!("cannot read {missing}")))
        }
        _ => found,
    }
}

/// What each of the checks says about one file, which is read and parsed once for all of them.
fn read(command: &str, project: &Path, relative: &str, checks: &[&dyn FileCheck]) -> Vec<Read> {
    if checks.is_empty() {
        return Vec::new();
    }
    let every = |detail: &str| checks.iter().map(|_| Err(lost(relative, detail))).collect();
    if !crate::context::command::inside(relative) {
        return every("outside the project");
    }
    let path = project.join(relative).to_string_lossy().into_owned();
    let Some(text) = read_text(Path::new(&path)) else {
        return every("cannot read");
    };
    let is_made = is_generated(&text);
    let concerned: Vec<bool> = checks.iter().map(|check| !is_made && check.concerns(&text)).collect();
    let quiet = || Ok(Vec::new());
    if !concerned.contains(&true) {
        return checks.iter().map(|_| quiet()).collect();
    }
    let opened = crate::engine::guard::file(command, relative, || {
        with_side_parsed(&path, &text, |parsed| {
            let file = Opened {
                parsed,
                nodes: OnceCell::new(),
            };
            let asked = checks.iter().zip(&concerned);
            asked
                .map(|(check, is_concerned)| {
                    if *is_concerned {
                        judged(*check, relative, &file)
                    } else {
                        quiet()
                    }
                })
                .collect::<Vec<Read>>()
        })
    });
    match opened.and_then(|found| found.ok_or_else(|| "cannot parse".to_string())) {
        Ok(found) => found,
        Err(why) => concerned
            .iter()
            .map(|is_concerned| {
                if *is_concerned {
                    Err(lost(relative, &why))
                } else {
                    quiet()
                }
            })
            .collect(),
    }
}

/// The answer of each check over the listed files, in the order of the checks.
fn answers(command: &'static str, project: &Path, names: &[String], checks: &[&dyn FileCheck]) -> Vec<Value> {
    let read: Vec<Vec<(usize, Read)>> = names
        .par_iter()
        .map(|name| {
            let asked = |(_, check): &(usize, &&dyn FileCheck)| check.considers(name) && !is_test(name);
            let (places, asked): (Vec<usize>, Vec<&dyn FileCheck>) = checks
                .iter()
                .enumerate()
                .filter(asked)
                .map(|(at, check)| (at, *check))
                .unzip();
            places.into_iter().zip(read(command, project, name, &asked)).collect()
        })
        .collect();
    let mut told: Vec<(Vec<Value>, Vec<Value>)> = checks.iter().map(|_| Default::default()).collect();
    for (at, result) in read.into_iter().flatten() {
        match result {
            Ok(found) => told[at].0.extend(found),
            Err(hand_back) => told[at].1.push(hand_back),
        }
    }
    let answers = checks.iter().zip(told);
    answers
        .map(|(check, (findings, hand_backs))| {
            report::facts(check.command(), hand_backs, json!({ "findings": findings }))
        })
        .collect()
}

fn write(out: &str, output: &Value) {
    crate::cli::args::write(out, &format!("{}\n", serde_json::to_string(output).expect("json")));
}

/// Answers `<command>` for a check that reads one file at a time.
pub fn each_file(args: &[String], check: &dyn FileCheck) {
    let command = check.command();
    let ListedProject { out, project, names } = ListedProject::read(command, args, |name| check.considers(name));
    let answers = answers(command, &project, &names, &[check]);
    write(&out, &answers[0]);
}

/// Answers several of those checks in one run: `{"checks": {"<command>": <what that command answers>}}`.
pub fn each_file_for_all(command: &'static str, args: &[String], known: &[&dyn FileCheck]) {
    let mut rules = None;
    let own = |flag: &str, arguments: &mut Args| {
        let is_own = flag == "--rules";
        if is_own {
            rules = Some(arguments.value("--rules"));
        }
        is_own
    };
    let ListedProject { out, project, names } = ListedProject::read_with(command, args, |_| true, own);
    let rules = rules.unwrap_or_else(|| crate::cli::fail(&format!("{command}: --rules is required")));
    let checks: Vec<&dyn FileCheck> = rules
        .split(',')
        .map(|rule| {
            let found = known.iter().find(|check| check.command() == rule);
            *found.unwrap_or_else(|| crate::cli::fail(&format!("{command}: unknown rule {rule}")))
        })
        .collect();
    let answers = answers(command, &project, &names, &checks);
    let by_rule: Map<String, Value> = checks
        .iter()
        .map(|check| check.command().to_string())
        .zip(answers)
        .collect();
    write(&out, &report::facts(command, Vec::new(), json!({ "checks": by_rule })));
}
