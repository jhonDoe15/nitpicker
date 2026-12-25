//! `no-sleep-before-assertion-in-tests` (#4509): a test that sleeps a fixed time and then asserts. A slow machine makes
//! it fail and a fast one wastes the time. A sleep in a loop polls, one in a closure or an `async` block is work the test
//! makes slow on purpose, a `tokio` sleep that is not awaited where it is written is a deadline or a slow future, and a
//! test that reads `elapsed()` is about time itself.
use super::outcome::can_be_too_short;
use super::tests;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{LOOPS, View, callee, report};

pub const ID: &str = "no-sleep-before-assertion-in-tests";

const BLOCKS: &str = "std::thread::sleep";
const SLEEPS: &[&str] = &["tokio::time::sleep", "async_std::task::sleep", "actix_rt::time::sleep"];
const PAUSES: &[&str] = &["tokio::time::pause", "tokio::time::advance"];

pub struct SleepBeforeAssertion;

/// Whether the future is awaited where it is made, not inside the arguments of another call.
fn awaited(view: &View, call: u32) -> bool {
    let Some(wait) = view
        .parent(call)
        .filter(|outer| view.kind(*outer) == "await_expression")
    else {
        return false;
    };
    view.parent(wait).is_none_or(|outer| view.kind(outer) != "arguments")
}

/// Whether the call is to a function of the file that does nothing but wait.
fn only_sleeps(view: &View, call: u32) -> bool {
    let Some(called) = view
        .field(call, "function")
        .filter(|function| view.kind(*function) == "identifier")
    else {
        return false;
    };
    let mut items = view.all().filter(|node| view.kind(*node) == "function_item");
    let item = items.find(|item| {
        view.field(*item, "name")
            .is_some_and(|name| view.text(name) == view.text(called))
    });
    let body = item
        .and_then(|item| view.field(item, "body"))
        .map(|body| view.children(body))
        .unwrap_or_default();
    let [only] = body else { return false };
    let mut held = *only;
    while matches!(view.kind(held), "expression_statement" | "await_expression") {
        let Some(inner) = view.children(held).first() else {
            return false;
        };
        held = *inner;
    }
    let slept = resolved(view, held).filter(|_| view.kind(held) == "call_expression");
    slept.is_some_and(|path| path == BLOCKS || SLEEPS.contains(&path.as_str()))
}

fn waits(view: &View, call: u32) -> bool {
    match resolved(view, call).as_deref() {
        Some(BLOCKS) => true,
        Some(path) if SLEEPS.contains(&path) => awaited(view, call),
        _ => only_sleeps(view, call),
    }
}

fn measures_or_pauses(view: &View, node: u32) -> bool {
    view.kind(node) == "call_expression"
        && (callee(view, node) == Some("elapsed")
            || resolved(view, node).is_some_and(|path| PAUSES.contains(&path.as_str())))
}

fn in_the_test_itself(view: &View, node: u32, test: u32) -> bool {
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != test) {
        let kind = view.kind(outer);
        if LOOPS.contains(&kind)
            || matches!(
                kind,
                "function_item" | "closure_expression" | "async_block" | "macro_invocation"
            )
        {
            return false;
        }
        at = outer;
    }
    true
}

impl crate::engine::FileRule for SleepBeforeAssertion {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("sleep") || file.text.contains("start_paused") {
            return;
        }
        let view = View::of(file);
        for test in tests(&view) {
            if view.below(test.node).any(|node| measures_or_pauses(&view, node)) {
                continue;
            }
            for call in view
                .below(test.node)
                .filter(|node| view.kind(*node) == "call_expression")
            {
                if waits(&view, call)
                    && in_the_test_itself(&view, call, test.node)
                    && can_be_too_short(&view, test.node, call, &|other| waits(&view, other))
                {
                    let message = "This test waits a fixed time and then asserts, so it fails on a slow machine. Wait \
                                   for the thing itself: join the task, read from a channel, or poll with a deadline."
                        .to_string();
                    report(&view, call, ID, message, out);
                }
            }
        }
    }
}
