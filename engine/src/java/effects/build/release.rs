use super::Build;
use crate::java::effects::classes::store::{Store, entry_key};
use crate::java::effects::kinds::imports::Exported;
use crate::java::effects::request::Module;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub struct Held<'a> {
    modules: &'a [Module],
    build: &'a Build,
    loaders: HashMap<String, AtomicUsize>,
    readers: Vec<AtomicUsize>,
    summaries: Vec<Mutex<Option<Arc<Exported>>>>,
    finished: Mutex<Vec<Value>>,
}

fn entries(module: &Module) -> HashSet<String> {
    module.loads().map(|(source, _)| entry_key(source)).collect()
}

fn last(readers: &AtomicUsize) -> bool {
    readers.fetch_sub(1, Ordering::AcqRel) == 1
}

impl<'a> Held<'a> {
    pub fn new(build: &'a Build, modules: &'a [Module]) -> Held<'a> {
        let mut loaders: HashMap<String, AtomicUsize> = HashMap::new();
        for entry in modules.iter().flat_map(entries) {
            *loaders.entry(entry).or_default().get_mut() += 1;
        }
        let mut readers: Vec<AtomicUsize> = modules.iter().map(|_| AtomicUsize::new(0)).collect();
        for home in build.needs.iter().flatten() {
            *readers[*home].get_mut() += 1;
        }
        let summaries = modules.iter().map(|_| Mutex::new(None)).collect();
        Held {
            modules,
            build,
            loaders,
            readers,
            summaries,
            finished: Mutex::default(),
        }
    }

    pub fn keep(&self, module: usize, found: Exported) {
        *self.summaries[module]
            .lock()
            .expect("no thread panics while it holds a summary") = Some(Arc::new(found));
    }

    pub fn summary(&self, module: usize) -> Option<Arc<Exported>> {
        self.summaries[module]
            .lock()
            .expect("no thread panics while it holds a summary")
            .clone()
    }

    fn kept(&self) -> usize {
        (0..self.summaries.len())
            .filter(|module| self.summary(*module).is_some())
            .count()
    }

    pub fn done(&self, store: &Store, module: usize) -> bool {
        let mut dropped = false;
        for entry in entries(&self.modules[module]) {
            if last(&self.loaders[&entry]) {
                dropped |= store.forget(&entry) > 0;
            }
        }
        for home in &self.build.needs[module] {
            if last(&self.readers[*home]) {
                let summary = self.summaries[*home]
                    .lock()
                    .expect("no thread panics while it holds a summary")
                    .take();
                dropped |= summary.is_some();
            }
        }
        dropped
    }

    pub fn record(&self, store: &Store, module: usize) {
        let output = &self.modules[module].output;
        let now = json!({ "output": output, "classes": store.decoded(), "summaries": self.kept() });
        self.finished
            .lock()
            .expect("no thread panics while it holds the list")
            .push(now);
    }

    pub fn stats(&self, store: &Store) -> Value {
        let finished = self
            .finished
            .lock()
            .expect("no thread panics while it holds the list")
            .clone();
        json!({ "modules": finished, "decodedAgain": store.decoded_again() })
    }
}
