//! `no-test-without-assertion` (#4509): a test that can only fail if the code under test panics by itself.
use super::{Test, asserts, checking, tests};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, callee, report};
use std::collections::{HashMap, HashSet};

pub const ID: &str = "no-test-without-assertion";

/// Module names that hold what several tests share, whose functions may assert.
const HELPERS: &[&str] = &["test", "common", "support", "fixture", "helper", "harness", "util"];

/// Macros that are known not to check anything. Any other macro may hold an assertion.
const INERT: &[&str] = &[
    "btreemap",
    "btreeset",
    "concat",
    "dbg",
    "debug",
    "env",
    "eprint",
    "eprintln",
    "error",
    "format",
    "hashmap",
    "hashset",
    "include_bytes",
    "include_str",
    "info",
    "json",
    "matches",
    "print",
    "println",
    "stringify",
    "trace",
    "vec",
    "warn",
    "write",
    "writeln",
];

pub struct TestWithoutAssertion;

/// Whether running `function` may fail the test: an assertion, a `?`, an `unwrap`, a call named for a check or taken
/// from a helper module, or a function of the file that does one of these.
fn can_fail(view: &View, functions: &HashMap<&str, Vec<u32>>, function: u32, seen: &mut HashSet<u32>) -> bool {
    if !seen.insert(function) {
        return false;
    }
    view.below(function).any(|node| match view.kind(node) {
        "try_expression" | "index_expression" => true,
        "identifier" | "scoped_identifier" => passed_on(view, functions, node, seen),
        "macro_invocation" => asserts(view, node) || unknown_macro(view, node),
        "await_expression" => waits_for_a_value(view, node),
        "let_declaration" => checked_by_the_compiler(view, functions, node),
        "call_expression" => {
            if checked_by_the_compiler(view, functions, node) {
                return true;
            }
            let Some(name) = callee(view, node) else { return false };
            let panics = matches!(name, "unwrap" | "unwrap_err" | "expect" | "expect_err") || checking(name);
            let local = functions.get(name).into_iter().flatten();
            panics || from_helper(view, node) || local.into_iter().any(|item| can_fail(view, functions, *item, seen))
        }
        _ => false,
    })
}

/// Whether the name is a function handed to another call, as in `.map(Result::unwrap)` or `.for_each(round_trip)`.
fn passed_on(view: &View, functions: &HashMap<&str, Vec<u32>>, node: u32, seen: &mut HashSet<u32>) -> bool {
    if view.parent(node).is_none_or(|outer| view.kind(outer) != "arguments") {
        return false;
    }
    let name = view.text(node).rsplit("::").next().unwrap_or_default();
    let local = functions.get(name).into_iter().flatten();
    matches!(name, "unwrap" | "expect") || local.into_iter().any(|item| can_fail(view, functions, *item, seen))
}

/// Whether the node only has to compile to prove something: a `let` of a function type, or a call of an empty generic
/// function such as `require_send::<T>()`.
fn checked_by_the_compiler(view: &View, functions: &HashMap<&str, Vec<u32>>, node: u32) -> bool {
    match view.kind(node) {
        "let_declaration" => view
            .field(node, "type")
            .is_some_and(|kind| view.kind(kind) == "function_type"),
        "call_expression" => {
            let generic = view
                .field(node, "function")
                .is_some_and(|function| view.kind(function) == "generic_function");
            let local = callee(view, node).and_then(|name| functions.get(name));
            generic
                && local.into_iter().flatten().any(|item| {
                    view.field(*item, "body")
                        .is_some_and(|body| view.children(body).is_empty())
                })
        }
        _ => false,
    }
}

fn unknown_macro(view: &View, node: u32) -> bool {
    let name = view.field(node, "macro").map(|name| view.text(name));
    name.is_some_and(|name| !INERT.contains(&name.rsplit("::").next().unwrap_or(name)))
}

/// Whether the test waits for a value it holds, such as a handle or a signal: the wait ending is then the check.
fn waits_for_a_value(view: &View, wait: u32) -> bool {
    view.children(wait)
        .first()
        .is_some_and(|value| matches!(view.kind(*value), "identifier" | "field_expression"))
}

/// The modules the file declares and reads from other files.
fn declared_modules<'f>(view: &View<'f>) -> Vec<&'f str> {
    let modules = view
        .all()
        .filter(|node| view.kind(*node) == "mod_item" && view.field(*node, "body").is_none());
    modules
        .filter_map(|node| view.field(node, "name").map(|name| view.text(name)))
        .collect()
}

fn from_helper(view: &View, call: u32) -> bool {
    let declared = declared_modules(view);
    let written = view
        .field(call, "function")
        .map(|function| view.text(function).to_string());
    [resolved(view, call), written].into_iter().flatten().any(|path| {
        let segments: Vec<&str> = path.split("::").collect();
        let modules = segments.get(..segments.len().saturating_sub(1)).unwrap_or_default();
        modules
            .iter()
            .any(|segment| declared.contains(segment) || HELPERS.iter().any(|helper| segment.contains(helper)))
    })
}

impl crate::engine::FileRule for TestWithoutAssertion {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("test") || file.text.contains("trybuild") {
            return;
        }
        let view = View::of(file);
        let mut functions: HashMap<&str, Vec<u32>> = HashMap::new();
        for node in view.all().filter(|node| view.kind(*node) == "function_item") {
            if let Some(name) = view.field(node, "name") {
                functions.entry(view.text(name)).or_default().push(node);
            }
        }
        for Test { node, name, marks } in tests(&view) {
            let expected = marks.iter().any(|mark| mark.starts_with("#[should_panic"));
            let returns = view.field(node, "return_type").is_some();
            if !expected && !returns && !can_fail(&view, &functions, node, &mut HashSet::new()) {
                let message = format!(
                    "Test `{name}` asserts nothing, so it passes whatever the code under test returns. Assert on the \
                     result or on the effect."
                );
                report(&view, node, ID, message, out);
            }
        }
    }
}
