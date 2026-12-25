//! `_CertainResult`: marks the places where a result has no failure to answer, so the preset does not report them
//! through clippy: an `expect` or `unwrap` on a regular expression whose whole text the source holds and that compiles,
//! and one on a `write!` into a `String`. `_CertainResult-in-tests` marks, in test code, a `let _ =` that drops the
//! result of removing a file or a folder; `_QuietErrorDrop` does that in other code. A mark has the place clippy gives
//! the same expression or statement.
mod dialect;
mod lazy;
mod patterns;
mod texts;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::dropped::{into_string, removal};
use crate::rust::rules::support::{View, callee, receiver};
use patterns::Pattern;
use rayon::prelude::*;
use std::sync::Mutex;
use texts::constants::Constants;
use texts::names::is_standard;

const ID: &str = "_CertainResult";
const REMOVED: &str = "_CertainResult-in-tests";
const MESSAGE: &str = "this has no failure to answer";

/// A regular expression that is unwrapped, waiting for the constants of the other files.
struct Waiting {
    finding: Finding,
    pattern: Pattern,
}

#[derive(Default)]
struct Facts {
    constants: Constants,
    waiting: Vec<Waiting>,
}

#[derive(Default)]
pub struct CertainResult(Mutex<Facts>);

/// A mark at the start of a node, its column counted in characters as rustc does.
fn mark(view: &View, node: u32, rule: &str) -> Finding {
    let text = &view.file.text;
    let start = view.nodes[node as usize].start;
    let (line, _) = view.place(text, start);
    let before = text[..start].rsplit('\n').next().unwrap_or_default();
    Finding {
        file: view.file.path.clone(),
        line,
        column: before.chars().count() + 1,
        rule: rule.to_string(),
        message: MESSAGE.to_string(),
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}

fn unwraps(view: &View, call: u32) -> bool {
    matches!(callee(view, call), Some("expect" | "unwrap"))
}

/// Whether a later call of the same chain unwraps too: clippy gives them all the same place.
fn unwrapped_again(view: &View, call: u32) -> bool {
    let start = view.nodes[call as usize].start;
    let outer = std::iter::successors(view.parent(call), |inner| view.parent(*inner));
    outer
        .take_while(|outer| view.nodes[*outer as usize].start == start)
        .any(|outer| unwraps(view, outer) || matches!(callee(view, outer), Some("expect_err" | "unwrap_err")))
}

impl CertainResult {
    fn read(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let last = |call: u32| unwraps(&view, call) && !unwrapped_again(&view, call);
        if file.text.contains("write") {
            let standard = |call: u32| receiver(&view, call).is_some_and(|made| is_standard(&view, made));
            for text in into_string(&view, last).into_iter().filter(|call| standard(*call)) {
                out.push(mark(&view, text, ID));
            }
        }
        let mut waiting = Vec::new();
        let compiled = file.text.contains("egex");
        let calls = view
            .all()
            .filter(|node| compiled && view.kind(*node) == "call_expression");
        for call in calls.filter(|call| last(*call)) {
            let pattern = receiver(&view, call).and_then(|made| Pattern::of(&view, made));
            let finding = mark(&view, call, ID);
            waiting.extend(pattern.map(|pattern| Waiting { finding, pattern }));
        }
        if let Ok(mut facts) = self.0.lock() {
            facts.constants.read(&view);
            facts.waiting.extend(waiting);
        }
    }
}

impl FileRule for CertainResult {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        match lazy::opened(file) {
            Some(opened) => self.read(&opened, out),
            None => self.read(file, out),
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let facts = self
            .0
            .lock()
            .map(|mut facts| std::mem::take(&mut *facts))
            .unwrap_or_default();
        let compiles = |waiting: &Waiting| waiting.pattern.compiles(&facts.constants);
        out.par_extend(
            facts
                .waiting
                .into_par_iter()
                .filter(compiles)
                .map(|waiting| waiting.finding),
        );
    }
}

pub struct RemovedInTests;

impl FileRule for RemovedInTests {
    fn id(&self) -> &'static str {
        REMOVED
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("remove_") {
            return;
        }
        let view = View::of(file);
        for removed in view.all().filter(|node| removal(&view, *node)) {
            out.push(mark(&view, removed, REMOVED));
        }
    }
}
