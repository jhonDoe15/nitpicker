//! `no-silent-error-drop`: a call made for what it changes whose error is thrown away, so nobody learns that the change
//! may not have happened. Calls of `std` and `tokio` are judged in the file; calls of the project's own functions once
//! every file is read, by whether the function returns a `Result`. It also marks, as `_QuietErrorDrop`, the `let _ =`
//! that lose nothing, so the preset does not report them through clippy.
mod branches;
mod form;
mod project;
mod sinks;
mod types;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, receiver, report};
use project::{Definitions, Target};
use std::path::Path;
use std::sync::Mutex;

const ID: &str = "no-silent-error-drop";
const QUIET: &str = "_QuietErrorDrop";

/// A drop of the result of a project function, waiting for what the function returns.
struct Waiting {
    finding: Finding,
    target: Target,
    /// Reported when dropping its failure loses nothing, to keep clippy quiet; otherwise when it can fail.
    quiet: bool,
}

#[derive(Default)]
struct Facts {
    definitions: Definitions,
    waiting: Vec<Waiting>,
}

#[derive(Default)]
pub struct SilentErrorDrop(Mutex<Facts>);

/// Whether a statement is a `let _ =` that drops the result of removing a file or a folder, and of nothing else.
pub fn removal(view: &View, node: u32) -> bool {
    let removes = |value: u32| match view.kind(value) {
        "await_expression" => view
            .children(value)
            .first()
            .is_some_and(|inner| project::is_removal(view, *inner)),
        _ => project::is_removal(view, value),
    };
    sinks::is_wildcard(view, node) && view.field(node, "value").is_some_and(removes)
}

/// The calls `wanted` picks whose receiver is a `write!` or `writeln!` into a `String`.
pub fn into_string(view: &View, wanted: impl Fn(u32) -> bool) -> Vec<u32> {
    let types = types::Types::of(view);
    let written = |call: &u32| receiver(view, *call).and_then(|made| sinks::writer(view, made));
    let calls = view
        .all()
        .filter(|node| view.kind(*node) == "call_expression" && wanted(*node));
    calls
        .filter(|call| written(call).is_some_and(|target| sinks::is_string(view, &types, target)))
        .collect()
}

/// Fuzz code calls a parser for what it does to the input, as a test does.
fn fuzz_code(file: &SourceFile) -> bool {
    let path = Path::new(&file.path);
    path.iter().any(|part| part == "fuzz_targets") || path.file_name().is_some_and(|name| name == "fuzzing.rs")
}

fn message(name: &str) -> String {
    format!("`{name}` can fail, and its error is dropped here, so nobody learns of it. Return it with `?`, or log it.")
}

impl FileRule for SilentErrorDrop {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if skipped_file(file) || fuzz_code(file) {
            return;
        }
        let view = View::of(file);
        let types = types::Types::of(&view);
        let definitions = project::definitions(&view, &types);
        let mut waiting = Vec::new();
        for quiet in sinks::quiet(&view, &types) {
            report(&view, quiet, QUIET, "nothing is lost here".to_string(), out);
        }
        for call in view
            .all()
            .filter(|node| matches!(view.kind(*node), "call_expression" | "macro_invocation"))
        {
            let Some(dropped) = form::dropped(&view, call) else {
                continue;
            };
            if sinks::excused(&view, dropped.at) {
                continue;
            }
            if let Some(name) = sinks::known(&view, &types, call) {
                if dropped.awaits_fit(sinks::is_tokio(&view, &types, call)) {
                    report(&view, dropped.at, ID, message(&name), out);
                }
            } else if let Some(target) = project::target(&view, &types, call, &dropped) {
                let mut found = Vec::new();
                report(&view, dropped.at, ID, message(&target.name), &mut found);
                if view.kind(dropped.at) == "let_declaration" {
                    report(&view, dropped.at, QUIET, "nothing is lost here".to_string(), &mut found);
                }
                waiting.extend(found.into_iter().map(|finding| Waiting {
                    quiet: finding.rule == QUIET,
                    finding,
                    target: target.clone(),
                }));
            }
        }
        if let Ok(mut facts) = self.0.lock() {
            facts.definitions.extend(definitions);
            facts.waiting.extend(waiting);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let facts = self
            .0
            .lock()
            .map(|mut facts| std::mem::take(&mut *facts))
            .unwrap_or_default();
        let holds = |waiting: &Waiting| match waiting.quiet {
            true => facts.definitions.loses_nothing(&waiting.target),
            false => facts.definitions.fails(&waiting.target),
        };
        out.extend(
            facts
                .waiting
                .iter()
                .filter(|waiting| holds(waiting))
                .map(|waiting| waiting.finding.clone()),
        );
    }
}
