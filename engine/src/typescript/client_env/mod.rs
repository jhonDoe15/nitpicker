//! `undefined-client-env`: an environment variable read in code that runs in the browser, where the bundler has left it
//! undefined. Next.js and Vite put only variables with a public prefix into browser code, and Next.js only where the
//! code spells out `process.env.NEXT_PUBLIC_NAME`. The read is often in a shared module that a client module imports.
mod apps;
mod code;
mod names;

use crate::engine::report::{self, Reason};
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::resolve::{Modules, take_unread, with_side_parsed};
use apps::{App, Bundler};
use code::live::{Found, Live, Want};
use code::module::Module;
use code::reads::Kind;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const COMMAND: &str = "undefined-client-env";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const MAX_DEPTH: usize = 8;

fn considered(relative: &str) -> bool {
    let extension = Path::new(relative).extension().and_then(|extension| extension.to_str());
    let support = [".stories.", ".config.", ".d.ts"].iter().any(|sign| relative.contains(sign))
        || relative.split('/').any(|folder| matches!(folder, "e2e" | "cypress" | "playwright" | ".storybook"));
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension)) && !is_test(relative) && !support
}

/// Code to read because the browser gets it, and the client module that leads there.
#[derive(Clone)]
struct Step {
    file: PathBuf,
    want: Want,
    origin: PathBuf,
}

struct Visit {
    found: Vec<(PathBuf, Found)>,
    next: Vec<Step>,
}

fn is_client(module: &Module) -> bool {
    module.has_directive("use client")
}

/// Whether the step's code is read here: a client module that another one imports is read on its own account.
fn is_read(module: &Module, step: &Step, app: &App) -> bool {
    match (step.file == step.origin, &step.want.name) {
        (true, None) => app.bundler == Bundler::Vite || is_client(module),
        (true, Some(_)) => true,
        (false, _) => step.want.asked.is_some() || !is_client(module),
    }
}

/// Reads one file for everything that is wanted from it.
fn visit(steps: &[&Step], app: &App) -> Option<Visit> {
    let file = &steps.first()?.file;
    let text = crate::engine::source::read_text(file)?;
    let mut visited = Visit { found: Vec::new(), next: Vec::new() };
    if is_generated(&text) {
        return Some(visited);
    }
    with_side_parsed(&file.to_string_lossy(), &text, |parsed| {
        let module = Module::of(parsed, app.bundler);
        if module.is_server_module() {
            return visited;
        }
        for step in steps.iter().filter(|step| is_read(&module, step, app)) {
            let live = Live::of(&module, app, &step.want);
            visited.found.extend(live.found.into_iter().map(|found| (step.origin.clone(), found)));
            if app.bundler == Bundler::Vite {
                continue;
            }
            visited.next.extend(live.next.into_iter().filter_map(|(source, want)| {
                let file = Modules::shared().followed(&source, file)?;
                Some(Step { file, want, origin: step.origin.clone() })
            }));
        }
        visited
    })
}

fn root(file: PathBuf, app: &App) -> Option<Step> {
    let text = crate::engine::source::read_text(&file)?;
    let page = app.is_page(&file, text.contains("use client"));
    let whole = match app.bundler {
        Bundler::Next => text.contains("use client"),
        Bundler::Vite => text.contains("import.meta.env"),
    };
    let name = page.then(|| "default".to_string());
    (whole || page).then(|| Step { origin: file.clone(), file, want: Want { name, ..Want::default() } })
}

fn message(kind: &Kind, app: &App, through: &str) -> String {
    match (kind, app.bundler) {
        (Kind::Private(name), Bundler::Next) => format!(
            "`{name}` is undefined in the browser: Next.js puts only variables that start with `NEXT_PUBLIC_` into \
             browser code, and this code runs there{through}. Read it on the server, in a Server Component, \
             `getServerSideProps` or a route, and pass on what the browser needs. Only if the value may be public, rename the variable to `NEXT_PUBLIC_{name}`."
        ),
        (Kind::Private(name), Bundler::Vite) => format!(
            "`{name}` is undefined here: Vite puts only variables that start with `VITE_` into `import.meta.env`. If the \
             value may be public, rename the variable to `VITE_{}`; otherwise keep it on the server.",
            name.trim_start_matches(names::PUBLIC)
        ),
        (Kind::Template(name), _) => format!(
            "A variable whose name starts with `{name}` is looked up by a computed name, which is undefined in the \
             browser: Next.js replaces only the text `process.env.NEXT_PUBLIC_...`. This code runs in the browser\
             {through}. List the variables, each written out."
        ),
        (Kind::Destructured(name), _) => format!(
            "`{name}` is undefined in the browser: Next.js replaces only the text `process.env.{name}`, and \
             `process.env` itself is empty there. This code runs in the browser{through}. Write `process.env.{name}`."
        ),
        (Kind::Computed(name), _) => format!(
            "`{name}` is looked up by a computed name, which is undefined in the browser: Next.js replaces only the text \
             `process.env.NEXT_PUBLIC_...`. This code runs in the browser{through}. Pass the value, written out as \
             `process.env.{name}`, instead of its name."
        ),
        (Kind::Whole(name), _) => format!(
            "`process.env` is empty in the browser, so `{name}` is missing from it: Next.js replaces only the text \
             `process.env.{name}`. This code runs in the browser{through}. List each public variable, as in \
             `{{ {name}: process.env.{name} }}`."
        ),
    }
}

fn shown(file: &Path, project: &Path) -> String {
    file.strip_prefix(project).unwrap_or(file).to_string_lossy().replace('\\', "/")
}

type Findings = BTreeMap<(String, (usize, usize)), String>;
/// Files that could not be read, and why.
type Unread = BTreeMap<PathBuf, String>;

/// Reads one file, and names a file that the reading of it needed and could not have.
fn read(app: &App, project: &Path, file: &Path, steps: &[&Step]) -> (Option<Visit>, Unread) {
    take_unread();
    let visited = crate::engine::guard::file(COMMAND, &shown(file, project), || visit(steps, app));
    let mut unread: Unread =
        take_unread().into_iter().map(|missing| (PathBuf::from(missing), "cannot read".to_string())).collect();
    match visited {
        Ok(Some(visited)) => (Some(visited), unread),
        Ok(None) => (None, unread.into_iter().chain([(file.to_path_buf(), "cannot parse".to_string())]).collect()),
        Err(why) => {
            unread.insert(file.to_path_buf(), why);
            (None, unread)
        }
    }
}

/// Reads the client modules of one app and, level by level, what they import.
fn check(app: &App, mut level: Vec<Step>, project: &Path) -> (Findings, Unread) {
    let mut findings = Findings::new();
    let mut unread = Unread::new();
    let mut seen: HashSet<(PathBuf, Want)> = HashSet::new();
    for _ in 0..MAX_DEPTH {
        level.retain(|step| seen.insert((step.file.clone(), step.want.clone())));
        let mut by_file: BTreeMap<&Path, Vec<&Step>> = BTreeMap::new();
        for step in &level {
            by_file.entry(&step.file).or_default().push(step);
        }
        let by_file: Vec<(&Path, Vec<&Step>)> = by_file.into_iter().collect();
        let visits: Vec<_> = by_file.par_iter().map(|(file, steps)| read(app, project, file, steps)).collect();
        let mut next = Vec::new();
        for (visited, lost) in visits {
            unread.extend(lost);
            let Some(visited) = visited else { continue };
            for (origin, Found { file, place, kind }) in visited.found {
                let file = PathBuf::from(file);
                let through = match file == origin {
                    true => String::new(),
                    false => format!(" through `{}`", shown(&origin, project)),
                };
                findings.entry((shown(&file, project), place)).or_insert_with(|| message(&kind, app, &through));
            }
            next.extend(visited.next);
        }
        level = next;
    }
    (findings, unread)
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new(COMMAND, args);
    let (mut out, mut project, mut files) = (None, None, None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--out" => out = Some(arguments.value("--out")),
            "--project" => project = Some(arguments.value("--project")),
            "--files" => files = Some(arguments.value("--files")),
            _ => arguments.unknown(&argument),
        }
    }
    let out = arguments.required(out, "--out");
    let project = arguments.required(project, "--project");
    let list = arguments.required(files, "--files");
    let project = std::path::absolute(&project).unwrap_or_else(|_| project.clone().into());
    let listed = crate::cli::args::read(&list);
    let mut names: Vec<String> = listed
        .lines()
        .map(|line| line.trim().replace('\\', "/"))
        .filter(|name| considered(name) && crate::context::command::inside(name))
        .collect();
    names.sort();
    names.dedup();
    let mut folders: HashMap<PathBuf, Option<Arc<App>>> = HashMap::new();
    let mut apps: BTreeMap<PathBuf, (Arc<App>, Vec<PathBuf>)> = BTreeMap::new();
    for file in names.iter().map(|name| project.join(name)) {
        let folder = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let app = folders.entry(folder).or_insert_with(|| App::of(&file, &project).map(Arc::new)).clone();
        if let Some(app) = app {
            apps.entry(app.root.clone()).or_insert_with(|| (app, Vec::new())).1.push(file);
        }
    }
    let (mut findings, mut hand_backs) = (Findings::new(), Vec::new());
    for (app, files) in apps.into_values() {
        let roots = files.into_par_iter().filter_map(|file| root(file, &app)).collect();
        let (found, unread) = check(&app, roots, &project);
        for (at, message) in found {
            findings.entry(at).or_insert(message);
        }
        hand_backs.extend(
            unread
                .iter()
                .map(|(file, why)| report::fact_hand_back(&shown(file, &project), Reason::Unparsed, Some(why))),
        );
    }
    let listed: HashSet<&String> = names.iter().collect();
    let findings: Vec<Value> = findings
        .into_iter()
        .filter(|((file, _), _)| listed.contains(file))
        .map(|((file, place), message)| report::finding(&file, COMMAND, place, None, &message, Map::new()))
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
