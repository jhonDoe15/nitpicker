//! `no-shared-temp-path-in-tests` (#4311): two tests of one file use and remove the same temp path. The tests of a
//! binary run on threads of one process, so a path named only from literals, constants, the process id and arguments
//! both tests pass is one file for both, and the first to remove it fails the other. The Rust form of
//! `pmd/SharedTempPathInTest` and the TypeScript rule of the same name. clippy has nothing for it.
use super::names::{Bound, Names};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, arguments, attributes, callee, receiver, report};
use std::collections::BTreeMap;

/// The rule id, as `rust-rules/<id>` names it.
pub const ID: &str = "no-shared-temp-path-in-tests";

/// Calls that take away what is at a path, which is what fails the other test.
const REMOVES: &[&str] = &["remove_file", "remove_dir", "remove_dir_all", "rename"];
const DEPTH: usize = 5;

/// Reports temp paths two tests of a file share.
pub struct SharedTempPath;

/// For each temp path, by the node that builds it: the tests that reach it, by the name they give it.
type Reached = BTreeMap<(String, u32), Vec<String>>;

fn holds_lock(view: &View, function: u32) -> bool {
    let calls = view.below(function).filter(|node| view.kind(*node) == "call_expression");
    calls.filter_map(|call| callee(view, call)).any(|name| name == "lock")
}

/// Closures that run once per process, so what they make is made for every test at once.
const ONCE: &[&str] = &["get_or_init", "get_or_try_init", "call_once", "new"];

fn runs_once(view: &View, node: u32) -> bool {
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        if view.kind(outer) == "closure_expression" {
            let call = view.parent(outer).and_then(|list| view.parent(list));
            if call.and_then(|call| callee(view, call)).is_some_and(|name| ONCE.contains(&name)) {
                return true;
            }
        }
        at = outer;
    }
    false
}

/// The `join` calls of a function that build a temp path the function then removes.
fn temp_paths(view: &View, function: u32) -> Vec<u32> {
    let joins = view.below(function).filter(|node| {
        view.kind(*node) == "call_expression" && callee(view, *node) == Some("join") && receiver(view, *node).is_some_and(|on| view.text(on).ends_with("temp_dir()"))
    });
    joins.filter(|join| !runs_once(view, *join) && removed(view, function, *join)).collect()
}

fn removed(view: &View, function: u32, join: u32) -> bool {
    let Some(holder) = view.parent(join).filter(|parent| view.kind(*parent) == "let_declaration") else { return false };
    let Some(name) = view.field(holder, "pattern").map(|pattern| view.text(pattern)) else { return false };
    let calls = view.below(function).filter(|node| view.kind(*node) == "call_expression" && callee(view, *node).is_some_and(|called| REMOVES.contains(&called)));
    calls.flat_map(|call| arguments(view, call)).any(|argument| {
        let used = if view.kind(argument) == "reference_expression" { view.field(argument, "value").unwrap_or(argument) } else { argument };
        view.kind(used) == "identifier" && view.text(used) == name
    })
}

struct Walk<'n, 'v, 'f> {
    names: &'n Names<'v, 'f>,
    reached: Reached,
}

impl Walk<'_, '_, '_> {
    /// Follows the calls of `function`, run by `test` with `bound` parameters, to the temp paths it reaches.
    fn visit(&mut self, test: &str, function: u32, bound: &Bound, depth: usize) {
        let view = self.names.view;
        if depth > DEPTH || holds_lock(view, function) {
            return;
        }
        for join in temp_paths(view, function) {
            let Some(name) = arguments(view, join).first().and_then(|first| self.names.read(function, *first, bound, 0)) else { continue };
            let tests = self.reached.entry((name, join)).or_default();
            if !tests.iter().any(|known| known == test) {
                tests.push(test.to_string());
            }
        }
        let plain = |call: &u32| view.kind(*call) == "call_expression" && view.field(*call, "function").is_some_and(|named| view.kind(named) == "identifier");
        for call in view.below(function).filter(plain) {
            let Some(item) = callee(view, call).and_then(|name| self.names.functions.get(name)).copied().filter(|item| *item != function) else { continue };
            let Some(parameters) = view.field(item, "parameters") else { continue };
            let patterns = view.children(parameters).iter().filter_map(|parameter| view.field(*parameter, "pattern"));
            let values = arguments(view, call);
            let next: Bound = patterns
                .zip(values)
                .filter_map(|(pattern, value)| Some((view.text(pattern).to_string(), self.names.read(function, value, bound, 0)?)))
                .collect();
            self.visit(test, item, &next, depth + 1);
        }
    }
}

impl crate::engine::FileRule for SharedTempPath {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("temp_dir()") {
            return;
        }
        let view = View::of(file);
        let names = Names::new(&view);
        let mut walk = Walk { names: &names, reached: Reached::new() };
        for function in view.all().filter(|node| view.kind(*node) == "function_item") {
            let marks = attributes(&view, function);
            let is_test = marks.iter().any(|mark| mark.starts_with("#[test") || mark.contains("::test"));
            let serial = marks.iter().any(|mark| mark.contains("serial"));
            if let Some(name) = view.field(function, "name").filter(|_| is_test && !serial) {
                walk.visit(view.text(name), function, &Bound::new(), 0);
            }
        }
        let mut reported = Vec::new();
        for ((_, join), tests) in &walk.reached {
            if tests.len() < 2 || reported.contains(join) {
                continue;
            }
            reported.push(*join);
            let message = format!(
                "Tests `{}` and `{}` run at the same time and use this temp path under the same name, so one can remove the other's file while it is in use: add a per-call counter to the name, or make a new folder for each call.",
                tests[0], tests[1]
            );
            report(&view, *join, ID, message, out);
        }
    }
}
