//! The checks that need the compiler's types: props and options nobody uses, and the design rules. This side works out
//! which files belong to the project's program and what each of them is, has the compiler answer, and judges.
mod checkable;
mod config;
mod model;
mod program;
mod roles;
mod session;
#[cfg(test)]
mod tests;
mod unused;
mod workspace;

use super::project::rules::scope::Packages;
use super::project::uses_react;
use crate::project::design;
use crate::project::design::facts::{Contract, Facts};
use crate::project::exceptions::Exceptions;
use crate::project::facts::{Module, Role, unique};
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use crate::typescript::typed;
use model::Model;
use model::published::{self, Surface};
pub use model::reads;
use model::reads::Reads;
use program::Program;
use roles::Files;
use serde::Deserialize;
use session::{Asked, Checks, Design, Exposed};
use std::collections::HashSet;
use std::path::PathBuf;
use workspace::Workspace;
use workspace::entries::Sources;
use workspace::importers;
use workspace::places::{Places, Repository};

const UNUSED_API: &str = "unused-api";
const DESIGN: &str = "design-signals";

/// What only Node knows: where the compiler is and what the run has set up already.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Given {
    /// The strict config of the project, in its folder.
    config: String,
    /// Where to read on when the config cannot be read.
    config_help: Option<String>,
    compiler: Option<PathBuf>,
    /// Why there is no compiler.
    unavailable: Option<String>,
    /// Where the run's compiler listens.
    server: Option<String>,
    /// The folder of the module names that the run has read already.
    scans: Option<PathBuf>,
    #[serde(default)]
    repository: Repository,
}

/// The findings of the typed checks, and those of the checks that could not run.
#[derive(Default)]
pub struct Judged {
    pub rows: Vec<Row>,
    pub failures: Vec<Row>,
}

impl Judged {
    fn add(&mut self, rule: &str, rows: Result<Vec<Row>, String>) {
        match rows {
            Ok(rows) => self.rows.extend(rows),
            Err(problem) => self.failures.push(Row::tool_error(rule, &problem)),
        }
    }
}

/// The project as the checks see it, before the compiler has said anything.
struct Plan<'p> {
    places: &'p Places<'p>,
    sources: Sources,
    program: Program,
}

fn module(file: &str) -> Module {
    Module {
        file: file.to_string(),
        role: Role::Production,
    }
}

fn has_components(project: &Project) -> bool {
    !project.layout.javascript && uses_react(project.policy.at(&["react", "enabled"]), &Packages::of(&project.root))
}

impl Plan<'_> {
    fn asked(&self, files: &Files, framework_defaults: &[String], published: bool) -> Result<Asked, String> {
        let project = self.places.project();
        let config = &self.program.config;
        let react = has_components(project);
        let prefix = |pattern: &String| pattern.strip_suffix('*').unwrap_or(pattern).to_string();
        Ok(Asked {
            config: config.text(&self.places.root, &self.program.root_names),
            unused_api: files.unused_api(react),
            design: typed::design::Input {
                files: files.designed(framework_defaults)?,
                any_specifier: config.base_url().is_some(),
                path_prefixes: config.paths.iter().map(|(pattern, _)| prefix(pattern)).collect(),
                published,
            },
        })
    }
}

fn shown<Fact>(facts: Vec<Exposed<Fact>>, surface: &Surface, mark: impl Fn(&mut Fact)) -> Vec<Fact> {
    let is_shown = |exposed: &Exposed<Fact>| match (&exposed.module_file, &exposed.exported_as) {
        (Some(file), _) => surface.covers_module(file),
        (None, Some(exported)) => exported.names.iter().any(|name| surface.covers(&exported.file, name)),
        (None, None) => false,
    };
    let marked = facts.into_iter().map(|exposed| {
        let is_shown = is_shown(&exposed);
        let mut fact = exposed.fact;
        if is_shown {
            mark(&mut fact);
        }
        fact
    });
    marked.collect()
}

fn design_rows(
    project: &Project,
    exceptions: &Exceptions,
    found: Design,
    known: Result<(Facts, Surface), String>,
) -> Result<Vec<Row>, String> {
    let (mut facts, surface) = known?;
    facts.types = shown(found.types, &surface, |found| found.published = true);
    facts.callables = shown(found.callables, &surface, |found| found.published = true);
    let contracts: Option<Vec<Contract>> = Option::deserialize(project.policy.at(&["protocols"]))
        .map_err(|problem| format!("the protocols of the policy: {problem}"))?;
    Ok(unique(design::findings(
        &facts,
        &contracts.unwrap_or_default(),
        exceptions,
        |_| true,
    )))
}

fn judged(
    project: &Project,
    given: &Given,
    exceptions: &Exceptions,
    repository: Repository,
    reads: impl FnOnce() -> Reads,
) -> Result<Judged, String> {
    let places = Places::new(project, repository)?;
    let workspace = Workspace::of(&places)?;
    let sources = Sources::of(project)?;
    let program = Program::of(&places, &workspace, &sources, given)?;
    let plan = Plan {
        places: &places,
        sources,
        program,
    };
    let framework_defaults: Vec<String> = Option::deserialize(project.policy.at(&["frameworks", "defaultExports"]))
        .map_err(|problem| format!("the default exports of the policy: {problem}"))?
        .unwrap_or_default();
    let files = Files::of(&plan.program.root_names, &places, &workspace);
    let entries = published::entry_files(&places, &workspace, &plan.sources)?;
    let asked = plan.asked(&files, &framework_defaults, !entries.is_empty())?;
    if asked.is_empty() {
        return Ok(Judged::default());
    }
    let model = Model {
        places: &places,
        workspace: &workspace,
        sources: &plan.sources,
        importers: importers::outside(&places, &workspace, &plan.program.root_names)?,
        framework_defaults,
    };
    let designed: Vec<&str> = asked.design.files.iter().map(|(_, file)| file.path.as_str()).collect();
    let known = || {
        let mut facts = Facts {
            modules: designed.iter().map(|file| module(file)).collect(),
            ..Facts::default()
        };
        let Reads {
            calls: mut called,
            mut modules,
        } = reads();
        let owned: HashSet<&str> = designed.iter().copied().collect();
        let calls = || model.add_calls(&owned, &mut called, &mut facts);
        let surface = || Surface::of(&entries, &plan.sources.paths(&workspace.packages));
        let (calls, (depth, surface)) =
            rayon::join(calls, || rayon::join(|| model.depths(&designed, &mut modules), surface));
        calls?;
        facts.depth = depth?;
        Ok((facts, surface))
    };
    let (answer, known) = std::thread::scope(|scope| {
        let answer = scope.spawn(|| asked.answer(given, &project.work));
        let known = known();
        (
            answer.join().unwrap_or_else(|_| Err("the engine stopped".to_string())),
            known,
        )
    });
    let Checks { unused_api, design } = answer?;
    let mut judged = Judged::default();
    judged.add(UNUSED_API, unused::rows(&unused_api, &files.files, exceptions));
    judged.add(DESIGN, design_rows(project, exceptions, design, known));
    Ok(judged)
}

/// Whether the request asks for the typed checks and names a compiler.
pub fn is_on(project: &Project) -> bool {
    #[derive(Deserialize)]
    struct Asked {
        unavailable: Option<String>,
    }
    let asked: Result<Option<Asked>, String> = project.given_fact("typed");
    matches!(asked, Ok(Some(Asked { unavailable: None })))
}

/// A project whose request names nothing for the typed checks has them turned off. `reads` waits for what others read
/// of the files.
pub fn rows(project: &Project, exceptions: &Exceptions, reads: impl FnOnce() -> Reads) -> Result<Judged, String> {
    let Some(mut given): Option<Given> = project.given_fact("typed")? else {
        return Ok(Judged::default());
    };
    let repository = std::mem::take(&mut given.repository);
    let judged = match &given.unavailable {
        Some(reason) => Err(reason.clone()),
        None => judged(project, &given, exceptions, repository, reads),
    };
    Ok(judged.unwrap_or_else(|problem| {
        let mut failed = Judged::default();
        let files: Vec<&str> = project.files.iter().map(String::as_str).collect();
        if checkable::any(project, &files, has_components(project)) {
            failed.add(UNUSED_API, Err(problem.clone()));
        }
        failed.add(DESIGN, Err(problem));
        failed
    }))
}
