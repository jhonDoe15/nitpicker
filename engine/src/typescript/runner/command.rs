//! `typescript-runner --request <file> --out <file>`: runs the runner that the request names and writes its report.
use super::{Project, Request, Runner};
use crate::cli::{Args, fail};
use crate::pass::{Opened, Step};
use crate::project::exceptions::Exceptions;
use crate::project::rows::Report;
use crate::typescript::structure;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

type Start = fn(Project) -> Result<Box<dyn Runner>, String>;

/// The runners by the name a request gives them.
const RUNNERS: &[(&str, Start)] = &[("structure", structure::check::start)];

struct Running {
    runner: Box<dyn Runner>,
    report: Report,
    exceptions: Exceptions,
    out: String,
}

impl Running {
    fn start(request: &Path, out: String) -> Result<Running, String> {
        let request = Request::read(request)?;
        let (_, start) = RUNNERS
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
        Ok(Running {
            report: Report::new(&analyzer, project.policy.records_metrics()),
            exceptions: project.exceptions()?,
            runner: start(project)?,
            out,
        })
    }

    fn answer(mut self) -> Result<(), String> {
        self.runner.finish(&mut self.report)?;
        File::create(&self.out)
            .map(BufWriter::new)
            .and_then(|mut file| {
                self.report.write(&self.exceptions, &mut file)?;
                file.flush()
            })
            .map_err(|problem| format!("cannot write {}: {problem}", self.out))
    }
}

impl Step for Running {
    fn files(&self) -> Vec<PathBuf> {
        self.runner.files()
    }

    fn read(&self, at: usize, file: &Opened) {
        self.runner.read(at, file);
    }

    fn finish(self: Box<Self>) {
        self.answer().unwrap_or_else(|problem| fail(&problem));
    }
}

pub fn step(args: &[String]) -> Box<dyn Step> {
    let mut arguments = Args::new("typescript-runner", args);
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
    Box::new(Running::start(request.as_ref(), out).unwrap_or_else(|problem| fail(&problem)))
}
