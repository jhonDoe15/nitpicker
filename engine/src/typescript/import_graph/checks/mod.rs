//! What the checks of a project's files find in its graph. One graph serves them all, so the call that makes it
//! writes the report of each.
mod architecture;
mod coupling;
mod cruised;
mod entry_points;
mod test_runtime;
mod view;

use super::rules::{Reported, Violation};
use crate::project::exceptions::Exceptions;
use crate::project::rows::{Report, Row};
use crate::typescript::runner::{self, Project};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use view::View;

pub use cruised::Cruised;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Check {
    Architecture,
    Coupling,
    EntryPoints,
    TestRuntime,
}

/// One report: whose findings it holds and the file it goes to.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Wanted {
    check: Check,
    analyzer: String,
    out: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Checks {
    /// The project, in a file as `typescript-runner` reads it.
    project: PathBuf,
    reports: Vec<Wanted>,
    /// Where the graph itself goes, for what else reads it.
    #[serde(default)]
    graph: Option<PathBuf>,
}

/// What the rules say of themselves, by name.
pub type Comments<'g> = HashMap<&'g str, &'g str>;

/// The graph as the checks read it.
pub struct Found<'g> {
    pub modules: Vec<Reported<'g>>,
    pub violations: Vec<Violation<'g>>,
    pub comments: Comments<'g>,
}

fn rows(check: Check, found: &Found, view: &View, project: &Project) -> Result<Vec<Row>, String> {
    let layout = &project.layout;
    match check {
        Check::Architecture => architecture::findings(found, layout),
        Check::Coupling => coupling::findings(view, project),
        Check::EntryPoints => Ok(project
            .existing_roots(&layout.source_roots)
            .into_iter()
            .flat_map(|root| entry_points::findings(view, root, layout))
            .collect()),
        Check::TestRuntime => test_runtime::findings(view, project),
    }
}

fn written(file: &Path, write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>) -> Result<(), String> {
    File::create(file)
        .map(BufWriter::new)
        .and_then(|mut out| {
            write(&mut out)?;
            out.flush()
        })
        .map_err(|problem| format!("cannot write {}: {problem}", file.display()))
}

fn write(wanted: &Wanted, rows: Vec<Row>, (project, exceptions): (&Project, &Exceptions)) -> Result<(), String> {
    let mut report = Report::new(&wanted.analyzer, project.policy.records_metrics());
    rows.into_iter().for_each(|row| report.add(row));
    written(&wanted.out, |out| report.write(exceptions, out))
}

impl Checks {
    pub fn read(file: &Path) -> Result<Checks, String> {
        let text = std::fs::read_to_string(file).map_err(|problem| format!("cannot read the checks: {problem}"))?;
        serde_json::from_str(&text).map_err(|problem| format!("the engine is older than this nitpicker: {problem}"))
    }

    /// Writes the graph to its file when one is asked for.
    pub fn keep(&self, graph: &impl Serialize) -> Result<(), String> {
        let Some(file) = &self.graph else {
            return Ok(());
        };
        written(file, |out| serde_json::to_writer(out, graph).map_err(Into::into))
    }

    /// Writes the reports. Says of each check that failed why, by the name of its analyzer: the others still count.
    pub fn write(&self, found: &Found) -> Result<BTreeMap<String, String>, String> {
        let project = Project::open(runner::Request::read(&self.project)?)?;
        let exceptions = project.exceptions()?;
        let view = View::new(&found.modules);
        let mut failed = BTreeMap::new();
        for wanted in &self.reports {
            let done = rows(wanted.check, found, &view, &project)
                .and_then(|rows| write(wanted, rows, (&project, &exceptions)));
            if let Err(problem) = done {
                failed.insert(wanted.analyzer.clone(), problem);
            }
        }
        Ok(failed)
    }
}
