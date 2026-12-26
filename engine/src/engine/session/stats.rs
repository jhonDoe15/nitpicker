//! The counters of `--debug build-stats=<file>`: one JSON line per unit, one per eviction and one for the session.
//! The memory numbers are the process's; with several units in flight, a unit's peak and classes read include what
//! the others did meanwhile (`inFlight` says how many ran at once).
use super::{Kinds, Running, Served, budget, units};
use crate::engine::stop::Stop;
use serde_json::{Value, json};
use std::io::Write;

pub struct Stats {
    file: Option<std::fs::File>,
    evicted: (usize, u64),
    kinds: Kinds,
}

fn mb(bytes: Option<u64>) -> Value {
    bytes.map_or(Value::Null, |bytes| json!(bytes >> 20))
}

impl Stats {
    pub fn open(kinds: Kinds) -> Stats {
        let path = crate::engine::settings::debug_value("build-stats").filter(|path| !path.is_empty());
        let file = path.map(|path| {
            std::fs::File::create(path)
                .unwrap_or_else(|problem| crate::cli::args::fail(&format!("session: cannot write {path}: {problem}")))
        });
        Stats {
            file,
            evicted: (0, 0),
            kinds,
        }
    }

    fn line(&mut self, value: &Value) {
        if let Some(file) = &mut self.file {
            let _ = writeln!(file, "{value}");
        }
    }

    pub fn unit(&mut self, unit: &Running, result: &Result<Served, Stop>, limit: u64) {
        if self.file.is_none() {
            return;
        }
        let (status, line, files, parts) = match result {
            Ok(served) => (
                "done",
                served.line.clone(),
                served.files,
                served
                    .parts
                    .iter()
                    .map(|(name, ms)| json!({ "name": name, "ms": ms }))
                    .collect(),
            ),
            Err(stopped) => ("failed", stopped.line.clone(), 0, Vec::new()),
        };
        self.line(&json!({
            "unit": unit.id,
            "kind": self.kinds[unit.kind].suffix(),
            "status": status,
            "line": line,
            "waitedMs": unit.waited.as_millis() as u64,
            "ms": unit.started.elapsed().as_millis() as u64,
            "files": files,
            "parts": parts,
            "inFlight": unit.in_flight,
            "estimateMb": unit.footprint >> 20,
            "rssStartMb": mb(unit.start_rss),
            "rssEndMb": mb(budget::resident()),
            "peakMb": mb(unit.peak_rss),
            "budgetMb": limit >> 20,
            "classesRead": units::classes_read(self.kinds).saturating_sub(unit.classes),
            "store": units::store(self.kinds),
        }));
    }

    pub fn evicted(&mut self, (entries, bytes): (usize, u64)) {
        if entries == 0 {
            return;
        }
        self.evicted = (self.evicted.0 + entries, self.evicted.1 + bytes);
        self.line(&json!({ "evicted": entries, "freedMb": bytes >> 20, "rssMb": mb(budget::resident()) }));
    }

    pub fn session(&mut self, units: usize, took: std::time::Duration) {
        let evicted = self.evicted;
        self.line(&json!({
            "session": units,
            "ms": took.as_millis() as u64,
            "peakMb": mb(budget::peak()),
            "evicted": evicted.0,
            "freedMb": evicted.1 >> 20,
            "store": units::store(self.kinds),
        }));
    }
}
