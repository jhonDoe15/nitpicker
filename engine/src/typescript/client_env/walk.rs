//! Follows the code that the browser gets from its first modules: first what is used, then what loading runs.
use super::apps::entries::is_droppable;
use super::apps::names::Source;
use super::apps::{App, Bundler};
use super::code::live::{Found, Live, Want};
use super::code::load;
use super::code::module::Module;
use super::code::reads::Kind;
use super::message::message;
use crate::cli::typescript::shown;
use crate::stated::facts::is_generated;
use crate::typescript::resolve::{Modules, take_unread, with_side_parsed};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};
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

/// A finding is known by its file, place and variable.
pub type Findings = BTreeMap<(String, (usize, usize), String), String>;
/// Files that could not be read, and why.
pub type Unread = BTreeMap<PathBuf, String>;

#[derive(Default)]
struct Visit {
    found: Vec<(PathBuf, Found)>,
    next: Vec<Step>,
    is_used: bool,
}

fn is_read(module: &Module, step: &Step, app: &App) -> bool {
    let is_client = || module.has_directive("use client");
    match (step.file == step.origin, &step.want.name) {
        (true, None) => app.bundler != Bundler::Next || is_client() || app.is_client_start(&step.file),
        (true, Some(_)) => true,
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
    let mut unread: Unread =
        take_unread().into_iter().map(|missing| (PathBuf::from(missing), "cannot read".to_string())).collect();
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
        visited.is_used |= live.is_used;
        visited.found.extend(live.found.into_iter().map(|found| (step.origin.clone(), found)));
        if app.bundler == Bundler::Vite && !process {
            continue;
        }
        visited.next.extend(live.next.into_iter().filter_map(|(source, want)| {
            let file = Modules::shared().followed(&source, file)?;
            Some(Step { file, want, origin: step.origin.clone(), process })
        }));
    }
    visited
}

fn through(file: &str, origin: &Path, project: &Path) -> String {
    let client = shown(origin, project);
    match shown(Path::new(file), project) == client {
        true => String::new(),
        false => format!(" through `{client}`"),
    }
}

fn record(findings: &mut Findings, app: &App, project: &Path, origin: &Path, found: Found) {
    let through = through(&found.file, origin, project);
    let file = shown(Path::new(&found.file), project);
    let text = message(found.kind, found.source, &found.name, app, &through);
    let is_one_call = |(at, place, _): &(String, (usize, usize), String)| *at == file && *place == found.place;
    if found.kind == Kind::Computed && findings.keys().any(is_one_call) {
        return;
    }
    findings.entry((file, found.place, found.name)).or_insert(text);
}

pub struct Walk<'a> {
    pub app: &'a App,
    pub project: &'a Path,
    pub findings: Findings,
    pub unread: Unread,
    /// The files that have something browser code uses, and the client module that leads there.
    used: BTreeMap<PathBuf, (PathBuf, bool)>,
}

impl<'a> Walk<'a> {
    pub fn new(app: &'a App, project: &'a Path) -> Walk<'a> {
        Walk { app, project, findings: Findings::new(), unread: Unread::new(), used: BTreeMap::new() }
    }

    /// Reads the client modules and, level by level, what they use of what they import.
    fn uses(&mut self, mut level: Vec<Step>) {
        let mut seen: HashSet<(PathBuf, Want, bool)> = HashSet::new();
        for _ in 0..MAX_DEPTH {
            level.sort_by(|one, other| (&one.origin, &one.file).cmp(&(&other.origin, &other.file)));
            level.retain(|step| seen.insert((step.file.clone(), step.want.clone(), step.process)));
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
                record(&mut self.findings, app, project, &origin, found);
            }
            level = next;
        }
    }

    /// The modules that loading the client modules loads, and the variables without which they throw.
    fn loads(&mut self, roots: &[Step]) {
        let mut queue: BTreeSet<(PathBuf, PathBuf, bool)> =
            roots.iter().map(|step| (step.origin.clone(), step.file.clone(), step.process)).collect();
        queue.extend(self.used.iter().map(|(file, (origin, process))| (origin.clone(), file.clone(), *process)));
        let mut seen: HashSet<PathBuf> = HashSet::new();
        while !queue.is_empty() {
            let level: Vec<_> =
                std::mem::take(&mut queue).into_iter().filter(|(_, file, _)| seen.insert(file.clone())).collect();
            let (app, project) = (self.app, self.project);
            let loaded: Vec<_> = level
                .par_iter()
                .map(|(_, file, process)| parsed(project, file, |parsed| load_one(app, file, *process, parsed)))
                .collect();
            for ((origin, file, process), ((causes, sources), lost)) in level.into_iter().zip(loaded) {
                self.unread.extend(lost);
                for cause in causes {
                    let load::values::Cause { name, file, place } = cause;
                    let found = Found { file, place, name, kind: Kind::Throws, source: Source::Process };
                    record(&mut self.findings, app, project, &origin, found);
                }
                for target in sources.iter().filter_map(|source| Modules::shared().followed(source, &file)) {
                    if !seen.contains(&target) && (self.used.contains_key(&target) || !is_droppable(&target)) {
                        queue.insert((origin.clone(), target, process));
                    }
                }
            }
        }
    }

    pub fn run(&mut self, mut roots: Vec<Step>) {
        roots.sort_by(|one, other| (&one.origin, one.process).cmp(&(&other.origin, other.process)));
        let mut by_load = Walk::new(self.app, self.project);
        self.uses(roots.clone());
        by_load.used = std::mem::take(&mut self.used);
        by_load.loads(&roots);
        self.unread.extend(by_load.unread);
        for (key, text) in by_load.findings {
            self.findings.insert(key, text);
        }
    }
}

type Loaded = (Vec<load::values::Cause>, Vec<String>);

fn load_one(app: &App, file: &Path, process: bool, parsed: &crate::typescript::ParsedFile) -> Loaded {
    let module = Module::of(parsed, app, process);
    if module.is_server_module() {
        return Loaded::default();
    }
    let server = match app.is_page(file, module.has_directive("use client")) {
        true => load::server_symbols(&module),
        false => HashSet::new(),
    };
    let sources = load::imports(&module, &server).into_iter().map(String::from).collect();
    (load::throws(&module, app, file, &server), sources)
}
