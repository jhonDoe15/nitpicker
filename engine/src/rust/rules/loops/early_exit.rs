//! `no-work-before-early-exit` (#2184): in a loop body or a per-element callback, an expensive call stored in a
//! `let` right before a cheap test that leaves the element without reading it.
use super::passes::optional::holds_one;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{LOOPS, PER_ELEMENT, View, bound, callee, calls, in_test, reads, receiver, report};

pub const ID: &str = "no-work-before-early-exit";
const EXPENSIVE: &[&str] = &[
    "read_to_string",
    "read_dir",
    "read_link",
    "metadata",
    "symlink_metadata",
    "canonicalize",
    "parse",
    "from_str",
    "from_slice",
    "from_reader",
    "from_value",
    "resolve",
    "compute",
    "analyze",
    "analyse",
    "load",
    "fetch",
    "query",
    "render",
    "decode",
    "deserialize",
    "compile",
];
const EXPENSIVE_PREFIXES: &[&str] = &[
    "parse_", "load_", "compute_", "resolve_", "analyze_", "analyse_", "fetch_", "render_", "decode_", "compile_",
];
const CHANGING: &[&str] = &[
    "push",
    "push_back",
    "push_front",
    "insert",
    "remove",
    "pop",
    "pop_front",
    "pop_back",
    "clear",
    "extend",
    "next",
    "take",
    "replace",
    "set",
    "send",
    "write",
    "write_all",
    "append",
    "truncate",
    "drain",
    "retain",
    "sort",
    "entry",
];

pub struct WorkBeforeEarlyExit;

fn expensive(view: &View, call: u32) -> bool {
    let name = callee(view, call).unwrap_or_default();
    let path = view
        .field(call, "function")
        .filter(|function| view.kind(*function) != "field_expression")
        .map(|function| view.text(function))
        .unwrap_or_default();
    EXPENSIVE.contains(&name) && (receiver(view, call).is_some() || path.contains("::"))
        || EXPENSIVE_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
        || path.starts_with("fs::")
        || path.starts_with("std::fs::")
}

fn cheap(view: &View, condition: u32) -> bool {
    calls(view, condition)
        .into_iter()
        .all(|call| !expensive(view, call) && callee(view, call).is_none_or(|name| !CHANGING.contains(&name)))
}

/// The expression a statement holds, or the statement itself when it is not an expression statement.
fn inner(view: &View, statement: u32) -> u32 {
    if view.kind(statement) == "expression_statement" {
        view.children(statement).first().copied().unwrap_or(statement)
    } else {
        statement
    }
}

/// Whether a block leaves the element: it ends in `continue`, `break` or `return`, or is only such a statement.
fn leaves(view: &View, block: u32) -> bool {
    let last = view.children(block).last().map(|statement| inner(view, *statement));
    last.is_some_and(|exit| {
        matches!(
            view.kind(exit),
            "continue_expression" | "break_expression" | "return_expression"
        )
    })
}

/// The early exit a statement is, if it is an `if` without `else` that leaves.
fn early_exit(view: &View, statement: u32) -> Option<u32> {
    let held = inner(view, statement);
    (view.kind(held) == "if_expression"
        && view.field(held, "alternative").is_none()
        && view.field(held, "consequence").is_some_and(|block| leaves(view, block)))
    .then_some(held)
}

/// Whether a block runs once per element: the body of a loop, or of a closure passed to an iterator adapter.
fn per_element(view: &View, block: u32) -> bool {
    let Some(owner) = view.parent(block) else { return false };
    if LOOPS.contains(&view.kind(owner)) {
        return true;
    }
    let call = view
        .parent(owner)
        .filter(|list| view.kind(owner) == "closure_expression" && view.kind(*list) == "arguments")
        .and_then(|list| view.parent(list));
    call.is_some_and(|call| {
        callee(view, call).is_some_and(|name| PER_ELEMENT.contains(&name))
            && !receiver(view, call).is_some_and(|on| holds_one(view, on))
    })
}

/// The names a value assigns to (`x = ..`, `x += ..`), which a later test may read.
fn assigned(view: &View, value: u32) -> Vec<String> {
    let assignment = |node: &u32| matches!(view.kind(*node), "assignment_expression" | "compound_assignment_expr");
    view.below(value)
        .filter(assignment)
        .filter_map(|node| view.field(node, "left"))
        .map(|left| view.text(left).to_string())
        .collect()
}

fn check_block(view: &View, block: u32, out: &mut Vec<Finding>) {
    for pair in view.children(block).windows(2) {
        let (stored, next) = (pair[0], pair[1]);
        if view.kind(stored) != "let_declaration" {
            continue;
        }
        let (Some(pattern), Some(value)) = (view.field(stored, "pattern"), view.field(stored, "value")) else {
            continue;
        };
        let Some(work) = calls(view, value).into_iter().find(|call| expensive(view, *call)) else {
            continue;
        };
        let Some(exit) = early_exit(view, next) else { continue };
        let names = bound(view, pattern);
        let condition = view.field(exit, "condition");
        let changed = assigned(view, value);
        if names.iter().chain(&changed).any(|name| reads(view, exit, name))
            || condition.is_none_or(|condition| !cheap(view, condition))
        {
            continue;
        }
        let message = format!(
            "`{}` runs for every element, before the cheap test on the next line leaves some of them without using it: move it after the test.",
            view.text(work)
        );
        report(view, work, ID, message, out);
    }
}

impl crate::engine::FileRule for WorkBeforeEarlyExit {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let blocks: Vec<u32> = view
            .all()
            .filter(|node| view.kind(*node) == "block" && per_element(&view, *node) && !in_test(&view, *node))
            .collect();
        for block in blocks {
            check_block(&view, block, out);
        }
    }
}
