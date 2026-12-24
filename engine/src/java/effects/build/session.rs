//! `effects-module` requests as the units of a build session: `<id>.effects-module.json` holds one module of an
//! `effects` request and `needs`, the ids of the modules it reads from. It is served once those are answered; one
//! that failed, or that had not arrived when the session stopped waiting, is analysed in the consumer's view. What
//! each module found out is kept for the whole session; decoded classes are kept until memory runs short, or until
//! a file of an entry changes.
use super::Build;
use crate::engine::session::{Estimate, Served, Units};
use crate::java::effects::classes::store::{Store, entry_key};
use crate::java::effects::kinds::imports::Exported;
use crate::java::effects::request::Module;
use crate::java::effects::{View, analyse, consumer_view, emit, fail};
use crate::java::types::index::entries::{canonical, folder_stamp};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Instant, SystemTime};

#[derive(Deserialize)]
struct Unit {
    #[serde(flatten)]
    module: Module,
    #[serde(default)]
    needs: Vec<String>,
}

struct Analysed {
    module: Module,
    behind: Vec<Arc<str>>,
    found: Arc<Exported>,
}

/// The bytes, the latest time and the count of the files of an entry.
type Stamp = (u64, Option<SystemTime>, u64);

struct Entry {
    stamp: Stamp,
    keys: HashSet<String>,
    used: u64,
}

#[derive(Default)]
struct State {
    needs: HashMap<String, Vec<String>>,
    analysed: HashMap<String, Arc<Analysed>>,
    store: Arc<Store>,
    entries: HashMap<PathBuf, Entry>,
    clock: u64,
    retired_reads: u64,
}

pub struct EffectsModules(LazyLock<Mutex<State>>);

pub static UNITS: EffectsModules = EffectsModules(LazyLock::new(Mutex::default));

fn key(id: &str) -> String {
    format!("effects:{id}")
}

fn read(request: &Path) -> Result<Unit, String> {
    let text = std::fs::read_to_string(request).map_err(|error| error.to_string())?;
    let unit: Unit = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let complete = !unit.module.id.is_empty() && !unit.module.output.is_empty();
    complete.then_some(unit).ok_or_else(|| "a module needs an id and an output".into())
}

fn stamp(path: &Path) -> Stamp {
    match std::fs::metadata(path) {
        Ok(found) if found.is_dir() => folder_stamp(path),
        Ok(found) => (found.len(), found.modified().ok(), 1),
        Err(_) => (0, None, 0),
    }
}

fn class_path(module: &Module) -> impl Iterator<Item = &String> {
    module.main.iter().chain(&module.classpath).chain(&module.dependency)
}

impl EffectsModules {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The analysed modules `unit` reads from, directly or through others, by id.
    fn behind_it(&self, unit: &Unit) -> Vec<Arc<Analysed>> {
        let state = self.state();
        let mut pending = unit.needs.clone();
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if id != unit.module.id && seen.insert(id.clone()) {
                pending.extend(state.needs.get(&id).into_iter().flatten().cloned());
            }
        }
        seen.iter().filter_map(|id| state.analysed.get(id).cloned()).collect()
    }

    /// The store to read a module's entries from: a new one when an entry changed since it was first read.
    fn store_for(&self, module: &Module, behind: &[Arc<str>]) -> Arc<Store> {
        let entries = class_path(module).map(String::as_str).chain(behind.iter().map(|entry| &**entry));
        let stamped: Vec<(PathBuf, &str, Stamp)> = entries
            .map(|entry| {
                let path = canonical(Path::new(entry));
                let stamp = stamp(&path);
                (path, entry, stamp)
            })
            .collect();
        let mut state = self.state();
        if stamped.iter().any(|(path, _, stamp)| state.entries.get(path).is_some_and(|known| known.stamp != *stamp)) {
            state.retired_reads += state.store.reads() as u64;
            state.store = Arc::default();
            state.entries.clear();
        }
        state.clock += 1;
        let used = state.clock;
        for (path, entry, stamp) in stamped {
            let known = state.entries.entry(path).or_insert_with(|| Entry { stamp, keys: HashSet::new(), used });
            known.keys.insert(entry_key(entry));
            known.used = used;
        }
        state.store.clone()
    }
}

impl Units for EffectsModules {
    fn suffix(&self) -> &'static str {
        "effects-module.json"
    }

    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    fn estimate(&self, request: &Path) -> Estimate {
        let Ok(unit) = read(request) else { return Estimate::default() };
        let mut estimate = Estimate { provides: Some(key(&unit.module.id)), ..Estimate::default() };
        if !consumer_view() {
            let others = unit.needs.iter().filter(|id| **id != unit.module.id);
            estimate.after = others.map(|id| key(id)).collect();
        }
        let module = &unit.module;
        let whole: HashSet<&String> = module.main.iter().chain(&module.dependency).collect();
        for entry in class_path(module) {
            let path = canonical(Path::new(entry));
            if !estimate.entries.contains(&path) {
                let bytes = stamp(&path).0;
                if whole.contains(entry) {
                    estimate.source_bytes += bytes;
                } else {
                    estimate.classpath_bytes += bytes;
                }
                estimate.entries.insert(path);
            }
        }
        self.state().needs.insert(unit.module.id, unit.needs);
        estimate
    }

    fn serve(&self, request: &Path) -> Served {
        let started = Instant::now();
        let unit = read(request).unwrap_or_else(|problem| fail(&format!("{}: {problem}", request.display())));
        let earlier = if consumer_view() { Vec::new() } else { self.behind_it(&unit) };
        let module = &unit.module;
        let behind: Vec<Arc<str>> = earlier
            .iter()
            .flat_map(|other| {
                class_path(&other.module).map(|entry| Arc::from(entry.as_str())).chain(other.behind.clone())
            })
            .collect();
        let store = self.store_for(module, &behind);
        let modules: Vec<&Module> = earlier.iter().map(|other| &other.module).chain([module]).collect();
        let behind: Vec<&[Arc<str>]> = earlier.iter().map(|other| other.behind.as_slice()).collect();
        let build = Build::last(&store, &modules, &behind);
        let at = earlier.len();
        let summaries = |home: usize| earlier.get(home).map(|other| other.found.clone());
        let (json, dump, found) = analyse(&store, module, &View { build: &build, at, summaries: &summaries });
        emit(module, &json, dump);
        let line = format!("effects-module: {}; {:.0} ms", module.id, started.elapsed().as_secs_f64() * 1e3);
        let behind = build.behind(at).to_vec();
        let found = Arc::new(found.unwrap_or_default());
        let analysed = Analysed { module: unit.module, behind, found };
        self.state().analysed.insert(analysed.module.id.clone(), Arc::new(analysed));
        Served { line, ..Served::default() }
    }

    fn keep(&self) {}

    fn evict(&self, named: &HashSet<PathBuf>, free: u64) -> (usize, u64) {
        let state = self.state();
        let mut unnamed: Vec<(&PathBuf, &Entry)> =
            state.entries.iter().filter(|(path, _)| !named.contains(*path)).collect();
        unnamed.sort_by_key(|(path, entry)| (entry.used, *path));
        let (mut dropped, mut freed) = (0, 0);
        for (_, entry) in unnamed {
            if freed >= free {
                break;
            }
            if entry.keys.iter().map(|key| state.store.forget(key)).sum::<usize>() > 0 {
                (dropped, freed) = (dropped + 1, freed + entry.stamp.0);
            }
        }
        (dropped, freed)
    }

    fn store(&self) -> serde_json::Value {
        let state = self.state();
        json!({ "effects": {
            "classesDecoded": state.store.decoded(),
            "decodedAgain": state.store.decoded_again(),
            "summariesKept": state.analysed.len(),
        } })
    }

    fn store_line(&self) -> String {
        match self.state().analysed.len() {
            0 => String::new(),
            modules => format!("effects summaries of {modules} modules kept"),
        }
    }

    fn classes_read(&self) -> u64 {
        let state = self.state();
        state.retired_reads + state.store.reads() as u64
    }
}
