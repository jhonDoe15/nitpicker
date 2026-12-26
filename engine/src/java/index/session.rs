use super::query::{Planned, View};
use super::report;
use super::store::Index;
use super::summary::{self, Role, SourceSet};
use crate::cli::args;
use crate::engine::session::{Estimate, Served, Units};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;

const SUFFIX: &str = "index-module.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: String,
    #[serde(default)]
    needs: Vec<String>,
    published: Option<bool>,
    sets: Vec<WrittenSet>,
    #[serde(default)]
    resources: Vec<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenSet {
    role: String,
    classes: Vec<PathBuf>,
    sources: Vec<PathBuf>,
    #[serde(default)]
    generated: Vec<PathBuf>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Finish {
    #[serde(default)]
    modules: Vec<Planned>,
    report: Option<String>,
}

#[derive(Default)]
struct State {
    index: Index,
    seen: HashSet<String>,
    repeated: HashSet<String>,
}

pub struct IndexModules(LazyLock<Mutex<State>>);

pub static UNITS: IndexModules = IndexModules(LazyLock::new(Mutex::default));

fn read(request: &Path) -> Result<(Request, Vec<SourceSet>), String> {
    let text = std::fs::read_to_string(request).map_err(|problem| problem.to_string())?;
    let mut request: Request = serde_json::from_str(&text).map_err(|problem| problem.to_string())?;
    let sets = std::mem::take(&mut request.sets).into_iter().map(|set| {
        let role = match set.role.as_str() {
            "main" => Role::Main,
            "test" => Role::Test,
            other => return Err(format!("unknown role {other}")),
        };
        Ok(SourceSet {
            role,
            classes: set.classes,
            sources: set.sources,
            generated: set.generated,
        })
    });
    let sets = sets.collect::<Result<_, _>>()?;
    Ok((request, sets))
}

impl IndexModules {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Units for IndexModules {
    fn suffix(&self) -> &'static str {
        SUFFIX
    }

    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    fn estimate(&self, request: &Path) -> Estimate {
        let Ok((request, sets)) = read(request) else {
            return Estimate::default();
        };
        let mut state = self.state();
        if !state.seen.insert(request.id.clone()) {
            state.repeated.insert(request.id.clone());
        }
        state.index.forget(&request.id);
        drop(state);
        let folders = sets.iter().flat_map(|set| &set.classes);
        let classpath_bytes = folders
            .map(|folder| crate::java::types::index::entries::folder_stamp(folder).0)
            .sum();
        Estimate {
            classpath_bytes,
            ..Estimate::default()
        }
    }

    fn serve(&self, path: &Path) -> Served {
        let started = Instant::now();
        let (request, sets) =
            read(path).unwrap_or_else(|problem| args::fail(&format!("index-module: {}: {problem}", path.display())));
        let mut summary = summary::read(&sets, &request.resources);
        let files = summary.types.len();
        let line = format!(
            "index-module: {}; {files} types; {:.0} ms",
            request.id,
            started.elapsed().as_secs_f64() * 1e3
        );
        let mut state = self.state();
        if state.repeated.contains(&request.id) {
            summary.problems.push("the module was sent more than once".into());
        }
        state.index.add(request.id, request.needs, request.published, summary);
        Served {
            line,
            files,
            ..Served::default()
        }
    }

    fn finish(&self, plan: &str) -> Result<(), String> {
        if plan.trim().is_empty() {
            return Ok(());
        }
        let finish: Finish =
            serde_json::from_str(plan).map_err(|problem| format!("the finish file is no plan: {problem}"))?;
        if let Some(path) = &finish.report {
            let _ = std::fs::remove_file(path);
        }
        let state = self.state();
        let view = View::new(&state.index, &finish.modules);
        if let Some(path) = &finish.report {
            args::write(path, &format!("{}\n", report::counters(&view)));
        }
        if let Some(path) = crate::engine::settings::debug_value("build-index").filter(|path| !path.is_empty()) {
            args::write(path, &report::answers(&view));
        }
        Ok(())
    }

    fn keep(&self) {}

    fn evict(&self, _: &HashSet<PathBuf>, _: u64) -> (usize, u64) {
        (0, 0)
    }

    fn store(&self) -> serde_json::Value {
        let state = self.state();
        let bytes: usize = state
            .index
            .modules
            .values()
            .map(|module| module.bytes().iter().sum::<usize>())
            .sum();
        serde_json::json!({ "index": { "modules": state.index.modules.len(), "bytes": bytes + state.index.names.bytes() } })
    }

    fn store_line(&self) -> String {
        match self.state().index.modules.len() {
            0 => String::new(),
            modules => format!("index of {modules} modules kept"),
        }
    }

    fn classes_read(&self) -> u64 {
        0
    }
}
