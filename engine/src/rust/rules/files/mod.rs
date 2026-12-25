mod helper;
mod loops;
mod ops;
#[cfg(test)]
mod tests;
mod value;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::methods;
use crate::rust::rules::per_item::graph::{called_in_file, declared_twice};
use crate::rust::rules::per_item::shape::deferred::{skipped_file, test_tooling};
use crate::rust::rules::support::{View, in_test};
use helper::{Does, Takes};
use ops::Op;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use value::{Context, File, Key, Kind};

pub const ID: &str = "no-unbuffered-file-io";

struct Handed {
    to: (String, usize),
    name: Option<String>,
    kind: Kind,
    borrowed: bool,
    repeated: bool,
}

enum Found {
    Here(String),
    There(Handed),
}

struct Candidate {
    key: Key,
    line: usize,
    column: usize,
    found: Found,
}

#[derive(Default)]
struct PerFile {
    facts: Arc<methods::Facts>,
    helpers: Vec<((String, usize), Takes)>,
    candidates: Vec<Candidate>,
}

#[derive(Default)]
pub struct UnbufferedFileIo(Mutex<BTreeMap<String, PerFile>>);

fn the_file(name: &Option<String>) -> String {
    name.as_ref()
        .map_or_else(|| "this file".to_string(), |name| format!("the file `{name}`"))
}

fn wrap(kind: Kind, writes: bool) -> String {
    let (library, finish) = match kind {
        Kind::Std => ("std", "flush()?"),
        Kind::Tokio => ("tokio", "flush().await?"),
    };
    if writes {
        format!("Wrap the file in `{library}::io::BufWriter::new(..)` and call `{finish}` after the last write.")
    } else {
        format!("Wrap the file in `{library}::io::BufReader::new(..)`.")
    }
}

fn message(op: &Op, file: &File) -> String {
    let named = the_file(&file.subject.name);
    let cost = match file.kind {
        Kind::Std => "is at least one system call",
        Kind::Tokio => "hands a few bytes to the blocking pool",
    };
    match op {
        Op::Write(call) => format!(
            "`{call}` writes to {named} without a buffer, so every pass of the loop {cost}. {}",
            wrap(file.kind, true)
        ),
        Op::Read(call) => format!(
            "`{call}` reads from {named} without a buffer, so every pass of the loop {cost}. {}",
            wrap(file.kind, false)
        ),
        Op::Encode(call) => format!(
            "`{call}` writes every token on its own, and this file has no buffer, so each is a system call. Wrap \
             the file in `let mut out = std::io::BufWriter::new(..)`, pass `&mut out` and call `out.flush()?` after \
             it."
        ),
        Op::Decode(call) => format!(
            "`{call}` reads a few bytes at a time, and this file has no buffer, so each read is a system call. Wrap \
             the file in `std::io::BufReader::new(..)`, or read it whole with `std::fs::read` first."
        ),
    }
}

fn handed_message(handed: &Handed, takes: Takes) -> String {
    let helper = handed.to.0.rsplit([':', '#']).next().unwrap_or_default();
    let does = if takes.writes { "writes to" } else { "reads" };
    format!(
        "`{helper}` {does} {} in small pieces without a buffer, so each is a system call. {}",
        the_file(&handed.name),
        wrap(handed.kind, takes.writes)
    )
}

fn repeated(context: &Context, node: u32, file: &File) -> bool {
    let loops = loops::around(context.view, node, file.subject.born);
    !loops.is_empty() && !loops::waits(context, &loops) && !loops::placed_on_purpose(context, &loops, &file.subject.key)
}

fn direct(context: &Context, node: u32) -> Option<(Key, Found)> {
    let (on, op) = ops::of(context, node)?;
    let file = context.file(on)?;
    if file.borrowed && !op.writes() || op.format() && file.kind == Kind::Tokio {
        return None;
    }
    let counts = if op.format() {
        let loops = loops::around(context.view, node, file.subject.born);
        !loops::placed_on_purpose(context, &loops, &file.subject.key)
    } else {
        repeated(context, node, &file)
    };
    counts.then(|| (file.subject.key.clone(), Found::Here(message(&op, &file))))
}

fn handed(context: &Context, call: u32) -> Vec<(Key, Found)> {
    let view = context.view;
    if view.kind(call) != "call_expression" {
        return Vec::new();
    }
    let given = context.arguments(call).into_iter().enumerate();
    let files: Vec<(usize, File)> = given.filter_map(|(at, one)| Some((at, context.file(one)?))).collect();
    if files.is_empty() {
        return Vec::new();
    }
    let Some(target) = called_in_file(view, call).or_else(|| methods::called(view, call)) else {
        return Vec::new();
    };
    let found = files.into_iter().map(|(at, file)| {
        let repeated = repeated(context, call, &file);
        let to = (target.clone(), at);
        let handed = Handed {
            to,
            name: file.subject.name,
            kind: file.kind,
            borrowed: file.borrowed,
            repeated,
        };
        (file.subject.key, Found::There(handed))
    });
    found.collect()
}

impl UnbufferedFileIo {
    fn keep(&self, file: &SourceFile, found: PerFile) {
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), found);
        }
    }
}

fn follow_methods(files: &mut BTreeMap<String, PerFile>) {
    let known: Vec<_> = files.values().map(|file| file.facts.clone()).collect();
    let index = methods::Index::of(known.iter());
    for candidate in files.values_mut().flat_map(|file| &mut file.candidates) {
        if let Found::There(handed) = &mut candidate.found {
            handed.to.0 = index.resolve(&handed.to.0).unwrap_or_default();
        }
    }
}

impl FileRule for UnbufferedFileIo {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        let mentions = ["File", "OpenOptions", "tempfile", "Write", "Read"];
        if skipped_file(file) || test_tooling(file) {
            return;
        }
        let facts = methods::Facts::of(file);
        if !mentions.iter().any(|word| file.text.contains(word)) {
            self.keep(
                file,
                PerFile {
                    facts,
                    ..PerFile::default()
                },
            );
            return;
        }
        let view = View::of(file);
        let context = Context::new(&view);
        let mut found = PerFile {
            facts,
            helpers: helper::of(&context),
            candidates: Vec::new(),
        };
        for node in view
            .all()
            .filter(|node| matches!(view.kind(*node), "call_expression" | "macro_invocation"))
        {
            let mut here: Vec<(Key, Found)> = direct(&context, node).into_iter().collect();
            here.extend(handed(&context, node));
            if here.is_empty() || in_test(&view, node) {
                continue;
            }
            let (line, column) = view.place(&file.text, view.nodes[node as usize].start);
            found.candidates.extend(here.into_iter().map(|(key, found)| Candidate {
                key,
                line,
                column,
                found,
            }));
        }
        self.keep(file, found);
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let mut files = self
            .0
            .lock()
            .map(|mut files| std::mem::take(&mut *files))
            .unwrap_or_default();
        follow_methods(&mut files);
        let twice = declared_twice(
            files
                .values()
                .flat_map(|file| file.helpers.iter().map(|((name, _), _)| name)),
        );
        let helpers: HashMap<&(String, usize), Takes> = files
            .values()
            .flat_map(|file| &file.helpers)
            .map(|(at, takes)| (at, *takes))
            .collect();
        for (path, file) in &files {
            let mut reported = HashSet::new();
            for candidate in &file.candidates {
                let message = match &candidate.found {
                    Found::Here(message) => Some(message.clone()),
                    Found::There(handed) => helpers
                        .get(&handed.to)
                        .filter(|_| !twice.contains(&handed.to.0))
                        .filter(|takes| takes.does > Does::Once || handed.repeated)
                        .filter(|takes| takes.writes || !handed.borrowed)
                        .map(|takes| handed_message(handed, *takes)),
                };
                let Some(message) = message.filter(|_| reported.insert(&candidate.key)) else {
                    continue;
                };
                out.push(Finding {
                    file: path.clone(),
                    line: candidate.line,
                    column: candidate.column,
                    rule: ID.to_string(),
                    message,
                    symbol: None,
                    priority: None,
                    arguments: None,
                    end: None,
                });
            }
        }
    }
}
