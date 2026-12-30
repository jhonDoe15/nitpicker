//! `typescript-runner --request <file> --out <file>`: runs the runner that the request names and writes its report.
use super::{Project, Request};
use crate::cli::{Args, fail};
use crate::project::rows::Report;
use crate::typescript::structure;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

type Runner = fn(&Project, &mut Report) -> Result<(), String>;

/// The runners by the name a request gives them.
const RUNNERS: &[(&str, Runner)] = &[("structure", structure::check::run)];

fn answer(request: &Path, out: &Path) -> Result<(), String> {
    let request = Request::read(request)?;
    let (_, runner) = RUNNERS
        .iter()
        .find(|(name, _)| *name == request.runner)
        .ok_or_else(|| {
            format!(
                "the engine is older than this nitpicker: it has no runner {}",
                request.runner
            )
        })?;
    let analyzer = request.analyzer.clone();
    let project = Project::open(request)?;
    let mut report = Report::new(&analyzer, project.policy.records_metrics());
    runner(&project, &mut report)?;
    let exceptions = project.exceptions()?;
    File::create(out)
        .map(BufWriter::new)
        .and_then(|mut file| {
            report.write(&exceptions, &mut file)?;
            file.flush()
        })
        .map_err(|problem| format!("cannot write {}: {problem}", out.display()))
}

pub fn run(rest: &[String]) {
    let mut arguments = Args::new("typescript-runner", rest);
    let (mut request, mut out) = (None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--request" => request = Some(arguments.value("--request")),
            "--out" => out = Some(arguments.value("--out")),
            other => arguments.unknown(other),
        }
    }
    let request = arguments.required(request, "--request");
    let out = arguments.required(out, "--out");
    if let Err(problem) = answer(request.as_ref(), out.as_ref()) {
        fail(&problem);
    }
}
