//! `no-skipped-pool-settings` and `no-ignored-global-init`: worker pool settings that never reach the work, and
//! the dropped result of a one-shot process-wide initialiser.
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, callee, calls, in_test, outer_function, reads, receiver, report};

pub const SKIPPED: &str = "no-skipped-pool-settings";
pub const IGNORED: &str = "no-ignored-global-init";
const SETTINGS: &[&str] = &["stack_size", "num_threads"];
const PARALLEL: &[&str] = &[
    "par_iter",
    "par_iter_mut",
    "into_par_iter",
    "par_chunks",
    "par_chunks_mut",
    "par_bridge",
    "par_sort",
    "par_sort_unstable",
    "par_sort_by",
    "par_sort_by_key",
    "par_sort_unstable_by",
    "par_extend",
    "par_drain",
    "par_windows",
    "par_split",
];
const PARALLEL_FUNCTIONS: &[&str] = &["join", "scope", "spawn", "in_place_scope"];
const INSIDE_POOL: &[&str] = &[
    "install",
    "scope",
    "spawn",
    "join",
    "in_place_scope",
    "spawn_fifo",
    "broadcast",
];
const ONE_SHOT: &[&str] = &[
    "build_global",
    "set_logger",
    "set_boxed_logger",
    "set_global_default",
    "try_init",
];
const DROPPING: &[&str] = &["ok", "unwrap_or_default"];

pub struct SkippedPoolSettings;
pub struct IgnoredGlobalInit;

fn is_parallel(view: &View, call: u32) -> bool {
    let name = callee(view, call).unwrap_or_default();
    if receiver(view, call).is_some() {
        return PARALLEL.contains(&name);
    }
    let function = view
        .field(call, "function")
        .map(|function| view.text(function))
        .unwrap_or_default();
    function.starts_with("rayon::") && PARALLEL_FUNCTIONS.contains(&name)
}

/// The settings a builder chain passes, by name.
fn settings(view: &View, chain: u32) -> Vec<&'static str> {
    let named: Vec<&str> = calls(view, chain)
        .into_iter()
        .filter_map(|call| callee(view, call))
        .collect();
    SETTINGS
        .iter()
        .copied()
        .filter(|setting| named.contains(setting))
        .collect()
}

/// Whether a call runs inside a closure handed to the pool named `pool`.
fn inside_pool(view: &View, call: u32, pool: &str) -> bool {
    let mut at = view.parent(call);
    while let Some(node) = at {
        if view.kind(node) == "call_expression"
            && callee(view, node).is_some_and(|name| INSIDE_POOL.contains(&name))
            && receiver(view, node).is_some_and(|on| reads(view, on, pool))
        {
            return true;
        }
        at = view.parent(node);
    }
    false
}

fn joined(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(" and ")
}

fn local_pool(view: &View, build: u32, named: &[&'static str], out: &mut Vec<Finding>) {
    let mut holder = view.parent(build);
    while let Some(node) = holder.filter(|node| view.kind(*node) != "let_declaration") {
        holder = if view.kind(node).ends_with("_expression") || view.kind(node) == "arguments" {
            view.parent(node)
        } else {
            None
        };
    }
    let Some(holder) = holder else { return };
    let Some(pattern) = view
        .field(holder, "pattern")
        .filter(|pattern| view.kind(*pattern) == "identifier")
    else {
        return;
    };
    let pool = view.text(pattern);
    let Some(function) = outer_function(view, holder) else {
        return;
    };
    let after = view.nodes[holder as usize].end;
    for call in calls(view, function)
        .into_iter()
        .filter(|call| view.nodes[*call as usize].start > after && is_parallel(view, *call))
    {
        if !inside_pool(view, call, pool) {
            let message = format!(
                "`{}` runs on the global pool, not on `{pool}`, so its {} does not apply: run it inside `{pool}.install(..)`.",
                view.text(call),
                joined(named)
            );
            report(view, call, SKIPPED, message, out);
        }
    }
}

fn global_pool(view: &View, build: u32, named: &[&'static str], out: &mut Vec<Finding>) {
    let Some(function) = outer_function(view, build) else {
        return;
    };
    let before = view.nodes[build as usize].start;
    for call in calls(view, function)
        .into_iter()
        .filter(|call| view.nodes[*call as usize].end < before && is_parallel(view, *call))
    {
        let message = format!(
            "`{}` starts the global pool with default settings before `build_global()` runs, so `build_global()` fails and its {} never applies: build the pool first.",
            view.text(call),
            joined(named)
        );
        report(view, call, SKIPPED, message, out);
    }
}

impl crate::engine::FileRule for SkippedPoolSettings {
    fn id(&self) -> &'static str {
        SKIPPED
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let builds: Vec<u32> = calls(&view, 0)
            .into_iter()
            .filter(|call| {
                matches!(callee(&view, *call), Some("build" | "build_global"))
                    && view.text(*call).contains("ThreadPoolBuilder")
            })
            .collect();
        for build in builds.into_iter().filter(|build| !in_test(&view, *build)) {
            let named = settings(&view, build);
            if named.is_empty() {
                continue;
            }
            if callee(&view, build) == Some("build_global") {
                global_pool(&view, build, &named, out);
            } else {
                local_pool(&view, build, &named, out);
            }
        }
    }
}

/// How the result of a one-shot call is thrown away, if it is: `let _ = ..`, `.ok();`, `.unwrap_or(());`,
/// `.unwrap_or_default();` or `drop(..)`.
fn dropped(view: &View, call: u32) -> Option<&'static str> {
    let outer = view.parent(call)?;
    match view.kind(outer) {
        // The wildcard `_` is an anonymous token: the tree keeps it in the declaration's marks, not as its pattern.
        "let_declaration" => match view.field(outer, "pattern") {
            Some(pattern) => view.text(pattern).starts_with('_'),
            None => view.marks(outer).split(' ').any(|mark| mark == "_"),
        }
        .then_some("`let _ =`"),
        "field_expression" => {
            let method = view
                .parent(outer)
                .filter(|method| view.kind(*method) == "call_expression")?;
            let name = callee(view, method)?;
            let unit = name == "unwrap_or" && view.text(method).ends_with("(())");
            let statement = view.parent(method).is_some_and(|holder| {
                view.kind(holder) == "expression_statement"
                    || view.kind(holder) == "let_declaration" && dropped(view, method).is_some()
            });
            ((DROPPING.contains(&name) || unit) && statement).then_some(if name == "ok" {
                "`.ok()`"
            } else {
                "a default"
            })
        }
        "arguments" => view
            .parent(outer)
            .filter(|drop| callee(view, *drop) == Some("drop") && receiver(view, *drop).is_none())
            .map(|_| "`drop(..)`"),
        _ => None,
    }
}

impl crate::engine::FileRule for IgnoredGlobalInit {
    fn id(&self) -> &'static str {
        IGNORED
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        for call in calls(&view, 0) {
            let Some(name) = callee(&view, call).filter(|name| ONE_SHOT.contains(name)) else {
                continue;
            };
            let Some(how) = dropped(&view, call) else { continue };
            if in_test(&view, call) {
                continue;
            }
            let message = format!(
                "`{name}()` fails when the process-wide instance was already set, and then its settings never apply; {how} drops that error. Handle or report it."
            );
            report(&view, call, IGNORED, message, out);
        }
    }
}
