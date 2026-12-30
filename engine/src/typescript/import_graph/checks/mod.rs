//! What the checks of a project's files find in its graph. One graph serves them all, so the call that makes it
//! writes the report of each.
mod architecture;
mod coupling;
mod entry_points;
mod view;

use super::config::rules::RuleSet;
use super::rules::{Reported, Violation};
use crate::project::exceptions::Exceptions;
use crate::project::rows::{Report, Row};
use crate::typescript::runner::{self, Project};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use view::View;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Check {
    Architecture,
    Coupling,
    EntryPoints,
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
}

/// The graph as the checks read it.
pub struct Found<'g> {
    pub modules: &'g [Reported<'g>],
    pub violations: &'g [Violation<'g>],
    pub rules: &'g RuleSet,
}

fn rows(check: Check, found: &Found, view: &View, project: &Project) -> Result<Vec<Row>, String> {
    let layout = &project.layout;
    match check {
        Check::Architecture => architecture::findings(found.violations, found.rules, (found.modules, layout)),
        Check::Coupling => coupling::findings(view, project),
        Check::EntryPoints => Ok(project
            .existing_roots(&layout.source_roots)
            .into_iter()
            .flat_map(|root| entry_points::findings(view, root, layout))
            .collect()),
    }
}

fn write(wanted: &Wanted, rows: Vec<Row>, (project, exceptions): (&Project, &Exceptions)) -> Result<(), String> {
    let mut report = Report::new(&wanted.analyzer, project.policy.records_metrics());
    rows.into_iter().for_each(|row| report.add(row));
    File::create(&wanted.out)
        .map(BufWriter::new)
        .and_then(|mut file| {
            report.write(exceptions, &mut file)?;
            file.flush()
        })
        .map_err(|problem| format!("cannot write {}: {problem}", wanted.out.display()))
}

impl Checks {
    /// Writes the reports. Says of each check that failed why, by the name of its analyzer: the others still count.
    pub fn write(&self, found: &Found) -> Result<BTreeMap<&str, String>, String> {
        let project = Project::open(runner::Request::read(&self.project)?)?;
        let exceptions = project.exceptions()?;
        let view = View::new(found.modules);
        let mut failed = BTreeMap::new();
        for wanted in &self.reports {
            let written = rows(wanted.check, found, &view, &project)
                .and_then(|rows| write(wanted, rows, (&project, &exceptions)));
            if let Err(problem) = written {
                failed.insert(wanted.analyzer.as_str(), problem);
            }
        }
        Ok(failed)
    }
}
