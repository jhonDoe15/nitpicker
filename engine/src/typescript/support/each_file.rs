//! A check that reads one source file of a project at a time, where a file may be judged by what it imports.
use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::pass::{Kept, Opened, Step};
use crate::stated::facts::is_test;
use crate::typescript::resolve::take_unread;
use crate::typescript::{EXTENSIONS, SharedFile};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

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

pub struct Check<M, F = fn(&SharedFile) -> Option<BTreeMap<u32, M>>> {
    pub command: &'static str,
    /// The check looks at files with this path.
    pub considered: fn(&str) -> bool,
    /// The text holds something to look at, so the file is worth parsing.
    pub concerned: fn(&str) -> bool,
    /// The messages, by where they start, unless there are too many components to read.
    pub found: F,
    pub messages: PhantomData<fn() -> M>,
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

/// The findings in one file, or the line that hands the file back.
type Read = Result<Vec<Value>, Value>;

impl<M: Into<Told>, F: Fn(&SharedFile) -> Option<BTreeMap<u32, M>>> Check<M, F> {
    fn findings(&self, relative: &str, parsed: &SharedFile) -> Result<Vec<Value>, String> {
        let found = (self.found)(parsed).ok_or("too many components to read")?;
        let rows = found.into_iter().map(|(start, message)| {
            let Told { message, data } = message.into();
            report::finding(relative, self.command, parsed.place_at(start), None, &message, data)
        });
        Ok(rows.collect())
    }

    fn read(&self, relative: &str, file: &Opened) -> Read {
        let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
        if !crate::context::command::inside(relative) {
            return Err(lost("outside the project"));
        }
        let text = file.text().ok_or_else(|| lost("cannot read"))?;
        if file.is_generated() || !(self.concerned)(text) {
            return Ok(Vec::new());
        }
        take_unread();
        let found = crate::engine::guard::file(self.command, relative, || {
            self.findings(relative, file.side().ok_or("cannot parse")?)
        });
        let found = found.and_then(|found| found).map_err(|why| lost(&why));
        match take_unread() {
            Some(missing) if found.as_ref().is_ok_and(Vec::is_empty) => Err(lost(&format!("cannot read {missing}"))),
            _ => found,
        }
    }
}

struct Listed<M, F> {
    check: Check<M, F>,
    project: ListedProject,
    read: Kept<Read>,
}

impl<M, F> Step for Listed<M, F>
where
    M: Into<Told>,
    F: Fn(&SharedFile) -> Option<BTreeMap<u32, M>> + Sync,
{
    fn files(&self) -> Vec<PathBuf> {
        self.project.paths()
    }

    fn read(&self, at: usize, file: &Opened) {
        self.read.keep(at, self.check.read(&self.project.names[at], file));
    }

    fn finish(self: Box<Self>) {
        let (mut findings, mut hand_backs) = (Vec::new(), Vec::new());
        for read in self.read.into_files() {
            match read {
                Ok(found) => findings.extend(found),
                Err(hand_back) => hand_backs.push(hand_back),
            }
        }
        let output = report::facts(self.check.command, hand_backs, json!({ "findings": findings }));
        let line = serde_json::to_string(&output).expect("json");
        crate::cli::args::write(&self.project.out, &format!("{line}\n"));
    }
}

/// `<command> --out <file> --project <folder> --files <list>` for such a check.
pub fn step<M, F>(args: &[String], check: Check<M, F>) -> Box<dyn Step>
where
    M: Into<Told> + 'static,
    F: Fn(&SharedFile) -> Option<BTreeMap<u32, M>> + Sync + 'static,
{
    let considered = |name: &str| (check.considered)(name) && !is_test(name);
    let project = ListedProject::read(check.command, args, considered);
    let read = Kept::of(project.names.len());
    Box::new(Listed { check, project, read })
}
