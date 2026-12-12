//! `no-work-before-early-exit` (#2184): in a loop body or a per-element callback, an expensive call stored in a
//! `let` right before a cheap test that leaves the element without reading it.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::rust::rules::support::{LOOPS, PER_ELEMENT, bound, callee, calls, in_test, reads, receiver, report};
use tree_sitter::Node;

pub const ID: &str = "no-work-before-early-exit";
const EXPENSIVE: &[&str] = &["read_to_string", "read_dir", "read_link", "metadata", "symlink_metadata", "canonicalize", "parse", "from_str", "from_slice", "from_reader", "from_value", "resolve", "compute", "analyze", "analyse", "load", "fetch", "query", "render", "decode", "deserialize", "compile"];
const EXPENSIVE_PREFIXES: &[&str] = &["parse_", "load_", "compute_", "resolve_", "analyze_", "analyse_", "fetch_", "render_", "decode_", "compile_"];
const CHANGING: &[&str] = &["push", "push_back", "push_front", "insert", "remove", "pop", "pop_front", "pop_back", "clear", "extend", "next", "take", "replace", "set", "send", "write", "write_all", "append", "truncate", "drain", "retain", "sort", "entry"];

pub struct WorkBeforeEarlyExit;

fn expensive(file: &SourceFile, call: Node) -> bool {
    let name = callee(file, call).unwrap_or_default();
    let path = call.child_by_field_name("function").filter(|function| function.kind() != "field_expression").map(|function| file.text_of(function)).unwrap_or_default();
    EXPENSIVE.contains(&name) && (receiver(call).is_some() || path.contains("::")) || EXPENSIVE_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) || path.starts_with("fs::") || path.starts_with("std::fs::")
}

fn cheap(file: &SourceFile, condition: Node) -> bool {
    calls(condition).into_iter().all(|call| !expensive(file, call) && callee(file, call).is_none_or(|name| !CHANGING.contains(&name)))
}

/// Whether a block leaves the element: it ends in `continue`, `break` or `return`, or is only such a statement.
fn leaves(block: Node) -> bool {
    let last = named_children(block).into_iter().last();
    let last = last.map(|statement| if statement.kind() == "expression_statement" { statement.named_child(0).unwrap_or(statement) } else { statement });
    last.is_some_and(|exit| matches!(exit.kind(), "continue_expression" | "break_expression" | "return_expression"))
}

/// The early exit a statement is, if it is an `if` without `else` that leaves.
fn early_exit(statement: Node) -> Option<Node> {
    let inner = if statement.kind() == "expression_statement" { statement.named_child(0)? } else { statement };
    (inner.kind() == "if_expression" && inner.child_by_field_name("alternative").is_none() && inner.child_by_field_name("consequence").is_some_and(leaves)).then_some(inner)
}

/// Whether a block runs once per element: the body of a loop, or of a closure passed to an iterator adapter.
fn per_element(file: &SourceFile, block: Node) -> bool {
    let Some(owner) = parent(block) else { return false };
    if LOOPS.contains(&owner.kind()) {
        return true;
    }
    let call = parent(owner).filter(|list| owner.kind() == "closure_expression" && list.kind() == "arguments").and_then(parent);
    call.is_some_and(|call| callee(file, call).is_some_and(|name| PER_ELEMENT.contains(&name)))
}

/// The names a value assigns to (`x = ..`, `x += ..`), which a later test may read.
fn assigned(file: &SourceFile, value: Node) -> Vec<String> {
    let mut names = Vec::new();
    walk(value, |node| {
        if matches!(node.kind(), "assignment_expression" | "compound_assignment_expr") {
            if let Some(left) = node.child_by_field_name("left") {
                names.push(file.text_of(left).to_string());
            }
        }
    });
    names
}

fn check_block(file: &SourceFile, block: Node, out: &mut Vec<Finding>) {
    let statements = named_children(block);
    for pair in statements.windows(2) {
        let (stored, next) = (pair[0], pair[1]);
        if stored.kind() != "let_declaration" {
            continue;
        }
        let (Some(pattern), Some(value)) = (stored.child_by_field_name("pattern"), stored.child_by_field_name("value")) else { continue };
        let Some(work) = calls(value).into_iter().find(|call| expensive(file, *call)) else { continue };
        let Some(exit) = early_exit(next) else { continue };
        let names = bound(file, pattern);
        let condition = exit.child_by_field_name("condition");
        let changed = assigned(file, value);
        if names.iter().chain(&changed).any(|name| reads(file, exit, name)) || condition.is_none_or(|condition| !cheap(file, condition)) {
            continue;
        }
        let message = format!("`{}` runs for every element, before the cheap test on the next line leaves some of them without using it: move it after the test.", file.text_of(work));
        report(file, work, ID, message, out);
    }
}

impl crate::engine::FileRule for WorkBeforeEarlyExit {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let mut blocks = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() == "block" && per_element(file, node) && !in_test(file, node) {
                blocks.push(node);
            }
        });
        for block in blocks {
            check_block(file, block, out);
        }
    }
}
