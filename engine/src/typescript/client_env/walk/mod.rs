//! Follows the code that the browser gets from its first modules: what is used, and what loading a module runs.
mod findings;
mod loads;

use super::apps::entries::Packages;
use super::apps::{App, Bundler};
use super::code::live::{Found, Live, Want};
use super::code::load::memo::Memo;
use super::code::module::Module;
use crate::cli::typescript::shown;
use crate::stated::facts::is_generated;
use crate::typescript::resolve::{Modules, take_unread, with_side_parsed};
use findings::{Crash, Findings};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "undefined-client-env";
const MAX_DEPTH: usize = 8;

/// Code to read because the browser gets it, and the client module that leads there.
#[derive(Clone)]
pub struct Step {
    pub file: PathBuf,
    pub want: Want,
    pub origin: PathBuf,
    /// Whether reads of `process.env` count.
    pub process: bool,
}

/// Files that could not be read, and why.
pub type Unread = BTreeMap<PathBuf, String>;

#[derive(Default)]
struct Visit {
    found: Vec<(PathBuf, Found)>,
    next: Vec<Step>,
    /// The browser runs code of the module itself, so it loads the module.
    is_used: bool,
}

fn is_read(module: &Module, step: &Step, app: &App) -> bool {
    let is_client = || module.has_directive("use client");
    match (step.file == step.origin, &step.want.name) {
        (true, None) => app.bundler != Bundler::Next || is_client() || app.is_client_start(&step.file),
        (true, Some(_)) => app.is_page(&step.file, is_client()),
        (false, _) => step.want.asked.is_some() || app.bundler != Bundler::Next || !is_client(),
    }
}

/// Parses a file for `run`, and names each file that this needed and could not have.
fn parsed<R: Default>(
    project: &Path,
    file: &Path,
    run: impl FnOnce(&crate::typescript::ParsedFile) -> R,
) -> (R, Unread) {
    take_unread();
    let answer = crate::engine::guard::file(COMMAND, &shown(file, project), || {
        let text = crate::engine::source::read_text(file)?;
        match is_generated(&text) {
            true => Some(R::default()),
            false => with_side_parsed(&file.to_string_lossy(), &text, run),
        }
    });
    let mut unread: Unread = take_unread()
        .into_iter()
        .map(|missing| (PathBuf::from(missing), "cannot read".to_string()))
        .collect();
    let answer = match answer {
        Ok(Some(answer)) => answer,
        Ok(None) => {
            unread.insert(file.to_path_buf(), "cannot parse".to_string());
            R::default()
        }
        Err(why) => {
            unread.insert(file.to_path_buf(), why);
            R::default()
        }
    };
    (answer, unread)
}

/// Reads one file for everything that is wanted from it.
fn visit(steps: &[&Step], app: &App, parsed: &crate::typescript::ParsedFile) -> Visit {
    let mut visited = Visit::default();
    let Some(first) = steps.first() else {
        return visited;
    };
    let (file, process) = (&first.file, first.process);
    let module = Module::of(parsed, app, process);
    if module.is_server_module() {
        return visited;
    }
    for step in steps.iter().filter(|step| is_read(&module, step, app)) {
        let live = Live::of(&module, app, &step.want);
        visited.is_used |= live.is_used || step.file == step.origin;
        visited
            .found
            .extend(live.found.into_iter().map(|found| (step.origin.clone(), found)));
        if app.bundler == Bundler::Vite && !process {
            continue;
        }
        visited.next.extend(live.next.into_iter().filter_map(|(source, want)| {
            let file = Modules::shared().followed(&source, file)?;
            Some(Step {
                file,
                want,
                origin: step.origin.clone(),
                process,
            })
        }));
    }
    visited
}

pub struct Walk<'a> {
    pub app: &'a App,
    pub project: &'a Path,
    pub findings: Findings,
    pub unread: Unread,
    /// The files whose code the browser runs, and the client module that leads there. Loading starts from these.
    used: BTreeMap<PathBuf, (PathBuf, bool)>,
    asked: HashSet<(PathBuf, Want, bool)>,
    loaded: HashSet<PathBuf>,
    crashes: Vec<(PathBuf, Crash)>,
    memo: Memo,
    packages: Packages,
}

impl<'a> Walk<'a> {
    pub fn new(app: &'a App, project: &'a Path) -> Walk<'a> {
        Walk {
            app,
            project,
            findings: Findings::default(),
            unread: Unread::new(),
            used: BTreeMap::new(),
            asked: HashSet::new(),
            loaded: HashSet::new(),
            crashes: Vec::new(),
            memo: Memo::default(),
            packages: Packages::default(),
        }
    }

    /// Reads the modules and, level by level, what they use of what they import.
    fn uses(&mut self, mut level: Vec<Step>) {
        for _ in 0..MAX_DEPTH {
            level.sort_by(|one, other| (&one.origin, &one.file).cmp(&(&other.origin, &other.file)));
            level.retain(|step| self.asked.insert((step.file.clone(), step.want.clone(), step.process)));
            let mut by_file: BTreeMap<(&Path, bool), Vec<&Step>> = BTreeMap::new();
            for step in &level {
                by_file.entry((&step.file, step.process)).or_default().push(step);
            }
            let by_file: Vec<_> = by_file.into_iter().collect();
            let (app, project) = (self.app, self.project);
            let visits: Vec<_> = by_file
                .par_iter()
                .map(|((file, _), steps)| parsed(project, file, |parsed| visit(steps, app, parsed)))
                .collect();
            let mut next = Vec::new();
            let mut found = Vec::new();
            for (((file, process), steps), (visited, lost)) in by_file.iter().zip(visits) {
                self.unread.extend(lost);
                if visited.is_used {
                    let origin = steps[0].origin.clone();
                    self.used.entry(file.to_path_buf()).or_insert((origin, *process));
                }
                found.extend(visited.found);
                next.extend(visited.next);
            }
            found.sort();
            for (origin, found) in found {
                self.findings.read(app, project, &origin, found);
            }
            level = next;
        }
    }

    pub fn run(&mut self, mut roots: Vec<Step>) {
        roots.sort_by(|one, other| (&one.origin, one.process).cmp(&(&other.origin, other.process)));
        while !roots.is_empty() {
            self.uses(roots);
            roots = self.loads();
        }
        self.crashes.sort();
        for (origin, crash) in std::mem::take(&mut self.crashes) {
            self.findings.crash(self.app, self.project, &origin, &crash);
        }
        self.findings.settle();
    }
}
