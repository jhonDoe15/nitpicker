//! `no-skipped-pool-settings` and `no-ignored-global-init`: worker pool settings that never reach the work, and
//! the dropped result of a one-shot process-wide initialiser.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, parent, walk};
use crate::rust::rules::support::{callee, calls, in_test, outer_function, reads, receiver, report};
use tree_sitter::Node;

pub const SKIPPED: &str = "no-skipped-pool-settings";
pub const IGNORED: &str = "no-ignored-global-init";
const SETTINGS: &[&str] = &["stack_size", "num_threads"];
const PARALLEL: &[&str] = &["par_iter", "par_iter_mut", "into_par_iter", "par_chunks", "par_chunks_mut", "par_bridge", "par_sort", "par_sort_unstable", "par_sort_by", "par_sort_by_key", "par_sort_unstable_by", "par_extend", "par_drain", "par_windows", "par_split"];
const PARALLEL_FUNCTIONS: &[&str] = &["join", "scope", "spawn", "in_place_scope"];
const INSIDE_POOL: &[&str] = &["install", "scope", "spawn", "join", "in_place_scope", "spawn_fifo", "broadcast"];
const ONE_SHOT: &[&str] = &["build_global", "set_logger", "set_boxed_logger", "set_global_default", "try_init"];
const DROPPING: &[&str] = &["ok", "unwrap_or_default"];

pub struct SkippedPoolSettings;
pub struct IgnoredGlobalInit;

fn is_parallel(file: &SourceFile, call: Node) -> bool {
    let name = callee(file, call).unwrap_or_default();
    if receiver(call).is_some() {
        return PARALLEL.contains(&name);
    }
    let function = call.child_by_field_name("function").map(|function| file.text_of(function)).unwrap_or_default();
    function.starts_with("rayon::") && PARALLEL_FUNCTIONS.contains(&name)
}

/// The settings a builder chain passes, by name.
fn settings(file: &SourceFile, chain: Node) -> Vec<&'static str> {
    let named: Vec<&str> = calls(chain).into_iter().filter_map(|call| callee(file, call)).collect();
    SETTINGS.iter().copied().filter(|setting| named.contains(setting)).collect()
}

/// Whether a call runs inside a closure handed to the pool named `pool`.
fn inside_pool(file: &SourceFile, call: Node, pool: &str) -> bool {
    let mut at = parent(call);
    while let Some(node) = at {
        if node.kind() == "call_expression" && callee(file, node).is_some_and(|name| INSIDE_POOL.contains(&name)) && receiver(node).is_some_and(|on| reads(file, on, pool)) {
            return true;
        }
        at = parent(node);
    }
    false
}

fn joined(names: &[&str]) -> String {
    names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(" and ")
}

fn local_pool(file: &SourceFile, build: Node, named: &[&'static str], out: &mut Vec<Finding>) {
    let mut holder = parent(build);
    while let Some(node) = holder.filter(|node| node.kind() != "let_declaration") {
        holder = if node.kind().ends_with("_expression") || node.kind() == "arguments" { parent(node) } else { None };
    }
    let Some(holder) = holder else { return };
    let Some(pattern) = holder.child_by_field_name("pattern").filter(|pattern| pattern.kind() == "identifier") else { return };
    let pool = file.text_of(pattern);
    let Some(function) = outer_function(holder) else { return };
    for call in calls(function).into_iter().filter(|call| call.start_byte() > holder.end_byte() && is_parallel(file, *call)) {
        if !inside_pool(file, call, pool) {
            let message = format!("`{}` runs on the global pool, not on `{pool}`, so its {} does not apply: run it inside `{pool}.install(..)`.", file.text_of(call), joined(named));
            report(file, call, SKIPPED, message, out);
        }
    }
}

fn global_pool(file: &SourceFile, build: Node, named: &[&'static str], out: &mut Vec<Finding>) {
    let Some(function) = outer_function(build) else { return };
    for call in calls(function).into_iter().filter(|call| call.end_byte() < build.start_byte() && is_parallel(file, *call)) {
        let message = format!("`{}` starts the global pool with default settings before `build_global()` runs, so `build_global()` fails and its {} never applies: build the pool first.", file.text_of(call), joined(named));
        report(file, call, SKIPPED, message, out);
    }
}

impl crate::engine::FileRule for SkippedPoolSettings {
    fn id(&self) -> &'static str {
        SKIPPED
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let mut builds = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() == "call_expression" && matches!(callee(file, node), Some("build" | "build_global")) && file.text_of(node).contains("ThreadPoolBuilder") {
                builds.push(node);
            }
        });
        for build in builds.into_iter().filter(|build| !in_test(file, *build)) {
            let named = settings(file, build);
            if named.is_empty() {
                continue;
            }
            if callee(file, build) == Some("build_global") {
                global_pool(file, build, &named, out);
            } else {
                local_pool(file, build, &named, out);
            }
        }
    }
}

/// How the result of a one-shot call is thrown away, if it is: `let _ = ..`, `.ok();`, `.unwrap_or(());`,
/// `.unwrap_or_default();` or `drop(..)`.
fn dropped(file: &SourceFile, call: Node) -> Option<&'static str> {
    let outer = parent(call)?;
    match outer.kind() {
        "let_declaration" => outer.child_by_field_name("pattern").filter(|pattern| file.text_of(*pattern).starts_with('_')).map(|_| "`let _ =`"),
        "field_expression" => {
            let method = parent(outer).filter(|method| method.kind() == "call_expression")?;
            let name = callee(file, method)?;
            let unit = name == "unwrap_or" && file.text_of(method).ends_with("(())");
            let statement = parent(method).is_some_and(|holder| holder.kind() == "expression_statement" || holder.kind() == "let_declaration" && dropped(file, method).is_some());
            ((DROPPING.contains(&name) || unit) && statement).then_some(if name == "ok" { "`.ok()`" } else { "a default" })
        }
        "arguments" => parent(outer).filter(|drop| callee(file, *drop) == Some("drop") && receiver(*drop).is_none()).map(|_| "`drop(..)`"),
        _ => None,
    }
}

impl crate::engine::FileRule for IgnoredGlobalInit {
    fn id(&self) -> &'static str {
        IGNORED
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        for call in calls(file.tree.root_node()) {
            let Some(name) = callee(file, call).filter(|name| ONE_SHOT.contains(name)) else { continue };
            let Some(how) = dropped(file, call) else { continue };
            if in_test(file, call) {
                continue;
            }
            let message = format!(
                "`{name}()` fails when the process-wide instance was already set, and then its settings never apply; {how} drops that error. Handle or report it."
            );
            report(file, call, IGNORED, message, out);
        }
    }
}
