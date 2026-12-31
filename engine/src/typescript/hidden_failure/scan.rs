use super::consumers;
use super::judged::{self, Found};
use super::losses::facts::Facts;
use super::message;
use crate::cli::typescript::shown;
use crate::engine::report::{self, Reason};
use crate::stated::facts::is_generated;
use crate::typescript::outlived_timeout::world::index::Index;
use crate::typescript::outlived_timeout::world::{Shelf, World, written};
use oxc_allocator::Allocator;
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) use crate::typescript::outlived_timeout::is_read;

const SIGNS: &[&str] = &[
    "Worker",
    "process(",
    ".work(",
    ".define(",
    "Processor",
    "consume(",
    "eachMessage",
    "eachBatch",
    "RabbitSubscribe",
    "SQSEvent",
    "SQSHandler",
    "handleMessage",
    "subscription(",
    "MessageBatch",
    "EventPattern",
];

fn consumes(file: &Path) -> bool {
    written(file).is_some_and(|text| SIGNS.iter().any(|sign| text.contains(sign)) && !is_generated(&text))
}

type Rows = Vec<((String, u64, u64), Value)>;

struct Scan<'a> {
    command: &'a str,
    project: &'a Path,
    index: Index,
    facts: Facts,
}

impl Scan<'_> {
    fn row(&self, found: &Found) -> Value {
        let file = found.site.file;
        let line = file.parsed.lines.line(found.start);
        let column = file.parsed.lines.column_utf16(file.parsed.text, found.start) + 1;
        let data = Map::from_iter([("subject".to_string(), json!(found.subject))]);
        report::finding(
            &shown(&file.path, self.project),
            self.command,
            (line as usize, column as usize),
            None,
            &message::of(self.project, found),
            data,
        )
    }

    fn keyed(&self, found: &Found) -> ((String, u64, u64), Value) {
        let value = self.row(found);
        let key = (
            value["file"].as_str().unwrap_or_default().to_string(),
            value["line"].as_u64().unwrap_or_default(),
            value["column"].as_u64().unwrap_or_default(),
        );
        (key, value)
    }

    fn checked(&self, path: &Path) -> Option<Rows> {
        let allocator = Allocator::default();
        let shelf = Shelf::new(&allocator);
        let world = World::new(&shelf, &self.index);
        let file = world.file(path)?;
        let mut rows = Vec::new();
        for consumer in consumers::found(&world, file) {
            let found = judged::judged(&world, &consumer, &self.facts);
            rows.extend(found.iter().map(|found| self.keyed(found)));
        }
        Some(if world.is_spent() { Vec::new() } else { rows })
    }

    fn read(&self, path: &Path) -> Result<Rows, Value> {
        let relative = shown(path, self.project);
        let found = crate::engine::guard::file(self.command, &relative, || self.checked(path));
        let lost = |why: &str| report::fact_hand_back(&relative, Reason::Unparsed, Some(why));
        found
            .map_err(|why| lost(&why))
            .and_then(|found| found.ok_or_else(|| lost("cannot parse")))
    }
}

fn gathered(read: Vec<Result<Rows, Value>>) -> (Vec<Value>, Vec<Value>) {
    let (mut findings, mut hand_backs) = (BTreeMap::new(), Vec::new());
    for result in read {
        match result {
            Ok(found) => findings.extend(found),
            Err(hand_back) => hand_backs.push(hand_back),
        }
    }
    (findings.into_values().collect(), hand_backs)
}

pub fn findings(command: &str, project: &Path, names: &[String]) -> (Vec<Value>, Vec<Value>) {
    let files: Vec<PathBuf> = names.iter().map(|name| project.join(name)).collect();
    let consuming: Vec<PathBuf> = files.par_iter().filter(|file| consumes(file)).cloned().collect();
    if consuming.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let index = Index::of(files.clone());
    let facts = Facts::of(&files, &index);
    let scan = Scan {
        command,
        project,
        index,
        facts,
    };
    gathered(consuming.par_iter().map(|path| scan.read(path)).collect())
}
