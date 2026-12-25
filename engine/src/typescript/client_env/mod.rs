//! `undefined-client-env`: an environment variable read in code that runs in the browser, where the bundler has left it
//! undefined. Next.js, Vite and Create React App put only variables with a public prefix into browser code, and Next.js
//! only where the code spells out `process.env.NEXT_PUBLIC_NAME`. The read is often in a shared module.
mod apps;
mod code;
mod message;
mod walk;

use crate::cli::typescript::{ListedProject, shown};
use crate::engine::report::{self, Reason};
use crate::stated::facts::is_test;
use crate::typescript::resolve::{Modules, with_side_parsed};
use apps::writes::Writes;
use apps::{App, Bundler, entries};
use code::live::Want;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use walk::{Step, Walk};

const COMMAND: &str = "undefined-client-env";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const MAX_SERVER_FILES: usize = 500;

fn considered(relative: &str) -> bool {
    let extension = Path::new(relative).extension().and_then(|extension| extension.to_str());
    let support = [".stories.", ".config.", ".d.ts"]
        .iter()
        .any(|sign| relative.contains(sign))
        || relative
            .split('/')
            .any(|folder| matches!(folder, "e2e" | "cypress" | "playwright" | ".storybook"));
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension)) && !is_test(relative) && !support
}

fn whole(file: PathBuf, process: bool) -> Step {
    Step {
        origin: file.clone(),
        file,
        want: Want::default(),
        process,
    }
}

/// The step that starts at this file, when the browser may get the file on its own account. The directive itself is
/// read once the file is parsed.
fn root(file: PathBuf, text: &str, app: &App) -> Option<Step> {
    let has_directive = text.contains("use client");
    let page = app.is_page(&file, has_directive);
    let is_first = match app.bundler {
        Bundler::Next => has_directive || app.is_client_start(&file),
        Bundler::Vite => text.contains("import.meta.env"),
        Bundler::ReactScripts => app.is_built_source(&file),
    };
    let mut step = (is_first || page).then(|| whole(file, app.bundler != Bundler::Vite))?;
    step.want.name = page.then(|| "default".to_string());
    Some(step)
}

/// The files that the servers Bun runs are made of: what they read is there.
fn server_files(app: &App) -> HashSet<PathBuf> {
    let mut queue = entries::bun_servers(app);
    let mut files: HashSet<PathBuf> = queue.iter().cloned().collect();
    while let Some(file) = queue.pop() {
        for source in Modules::shared().sources(&file).iter() {
            let found = Modules::shared().followed(source, &file);
            if let Some(found) = found.filter(|_| files.len() < MAX_SERVER_FILES)
                && files.insert(found.clone())
            {
                queue.push(found);
            }
        }
    }
    files
}

fn roots(app: &App, files: Vec<PathBuf>) -> Vec<Step> {
    let read = files.into_par_iter().filter_map(|file| {
        let text = crate::engine::source::read_text(&file)?;
        Some((Writes::of(&text), root(file, &text, app)))
    });
    let (writes, steps): (Vec<Writes>, Vec<Option<Step>>) = read.unzip();
    app.note(writes.into_iter().fold(Writes::default(), Writes::join));
    let mut steps: Vec<Step> = steps.into_iter().flatten().collect();
    if app.bundler == Bundler::Vite {
        let servers = server_files(app);
        steps.retain(|step| !servers.contains(&step.file));
        let (scripts, provides_process) = entries::page(app);
        let scripts = scripts.into_iter().filter(|script| script.is_file());
        steps.extend(scripts.map(|script| whole(script, !provides_process)));
    }
    steps
}

/// A file that parses cleanly, so that the walk can start from it.
fn is_parsed(file: &Path) -> bool {
    let text = crate::engine::source::read_text(file);
    text.is_some_and(|text| with_side_parsed(&file.to_string_lossy(), &text, |_| ()).is_some())
}

pub fn run(args: &[String]) {
    let is_read = |name: &str| considered(name) && crate::context::command::inside(name);
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, is_read);
    let mut folders: HashMap<PathBuf, Option<Arc<App>>> = HashMap::new();
    let mut apps: BTreeMap<PathBuf, (Arc<App>, Vec<PathBuf>)> = BTreeMap::new();
    for file in names.iter().map(|name| project.join(name)) {
        let folder = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let app = folders
            .entry(folder)
            .or_insert_with(|| App::of(&file, &project).map(Arc::new))
            .clone();
        if let Some(app) = app.filter(|app| !app.settings.is_unreadable) {
            apps.entry(app.root.clone())
                .or_insert_with(|| (app, Vec::new()))
                .1
                .push(file);
        }
    }
    let (mut findings, mut hand_backs) = (BTreeMap::new(), Vec::new());
    for (app, files) in apps.into_values() {
        let mut walk = Walk::new(&app, &project);
        walk.run(roots(&app, files));
        for (at, message) in walk.findings.0 {
            findings.entry(at).or_insert(message);
        }
        hand_backs.extend(
            walk.unread
                .iter()
                .filter(|(file, _)| !is_parsed(file))
                .map(|(file, why)| report::fact_hand_back(&shown(file, &project), Reason::Unparsed, Some(why))),
        );
    }
    let listed: HashSet<&String> = names.iter().collect();
    let findings: Vec<Value> = findings
        .into_iter()
        .filter(|((file, _, _), _)| listed.contains(file))
        .map(|((file, place, name), message)| {
            let data = Map::from_iter([("subject".to_string(), json!(name))]);
            report::finding(&file, COMMAND, place, None, &message, data)
        })
        .collect();
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
