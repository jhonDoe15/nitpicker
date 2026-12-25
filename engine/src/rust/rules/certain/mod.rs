//! `_CertainResult`: marks the places where a result has no failure to answer, so the preset does not report them
//! through clippy: an `expect` or `unwrap` on a regular expression whose whole text the source holds and that compiles,
//! and one on a `write!` into a `String`. `_CertainResult-in-tests` marks, in test code, a `let _ =` that drops the
//! result of removing a file or a folder; `_QuietErrorDrop` does that in other code. A mark has the place clippy gives
//! the same expression or statement.
mod constants;
mod patterns;
mod text;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::dropped::{into_string, removal};
use crate::rust::rules::support::{View, callee, receiver, report};
use constants::Constants;
use patterns::Pattern;
use std::sync::Mutex;

const ID: &str = "_CertainResult";
const REMOVED: &str = "_CertainResult-in-tests";
const MESSAGE: &str = "this has no failure to answer";
const LAZY: &[&str] = &["lazy_static", "thread_local"];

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

fn unwraps(view: &View, call: u32) -> bool {
    matches!(callee(view, call), Some("expect" | "unwrap"))
}

/// Whether a later call of the same chain unwraps too: clippy gives both the same place.
fn unwrapped_again(view: &View, call: u32) -> bool {
    let start = view.nodes[call as usize].start;
    let outer = std::iter::successors(view.parent(call), |inner| view.parent(*inner));
    outer
        .take_while(|outer| view.nodes[*outer as usize].start == start)
        .any(|outer| unwraps(view, outer))
}

/// The file with the statics of `lazy_static!` and `thread_local!` as plain items at their places, if it has any.
fn opened(file: &SourceFile) -> Option<SourceFile> {
    let view = View::of(file);
    let mut text = file.text.clone().into_bytes();
    let named = |node: &u32| {
        let name = view
            .field(*node, "macro")
            .map(|name| view.text(name))
            .unwrap_or_default();
        LAZY.contains(&name.rsplit("::").next().unwrap_or_default())
    };
    let mut found = false;
    for call in view
        .all()
        .filter(|node| view.kind(*node) == "macro_invocation")
        .filter(named)
    {
        let (start, end) = (view.nodes[call as usize].start, view.nodes[call as usize].end);
        let whole = &file.text[start..end];
        let (Some(open), Some(close)) = (whole.find('{'), whole.rfind('}')) else {
            continue;
        };
        let refs = whole.match_indices("static ref ").map(|(at, _)| at + "static ".len());
        let blanks = (0..=open)
            .chain(refs.flat_map(|at| at..at + "ref".len()))
            .chain(close..whole.len());
        for at in blanks
            .map(|at| start + at)
            .filter(|at| file.text.as_bytes()[*at] != b'\n')
        {
            text[at] = b' ';
        }
        found = true;
    }
    let text = String::from_utf8(text).ok().filter(|_| found)?;
    let tree = crate::engine::runner::parse_text(&text, &crate::rust::Rust)?;
    Some(SourceFile {
        path: file.path.clone(),
        text,
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    })
}

impl CertainResult {
    fn read(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let last = |call: u32| unwraps(&view, call) && !unwrapped_again(&view, call);
        if file.text.contains("write") {
            for text in into_string(&view, last) {
                report(&view, text, ID, MESSAGE.to_string(), out);
            }
        }
        let mut waiting = Vec::new();
        let compiled = file.text.contains("egex");
        let calls = view
            .all()
            .filter(|node| compiled && view.kind(*node) == "call_expression");
        for call in calls.filter(|call| last(*call)) {
            if let Some(pattern) = receiver(&view, call).and_then(|made| Pattern::of(&view, made)) {
                let mut found = Vec::new();
                report(&view, call, ID, MESSAGE.to_string(), &mut found);
                waiting.extend(found.pop().map(|finding| Waiting { finding, pattern }));
            }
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
        let lazy = LAZY.iter().any(|name| file.text.contains(name));
        match lazy.then(|| opened(file)).flatten() {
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
        out.extend(
            facts
                .waiting
                .into_iter()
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
            report(&view, removed, REMOVED, MESSAGE.to_string(), out);
        }
    }
}
