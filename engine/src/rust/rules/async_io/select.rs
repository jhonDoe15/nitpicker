use super::{Model, View, path};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{arguments, callee, in_test, receiver, report};

pub struct CancelledIo;

fn numeric_read(method: &str) -> bool {
    let Some(number) = method.strip_prefix("read_") else { return false };
    let number = number.strip_suffix("_le").unwrap_or(number);
    matches!(number, "u16" | "u32" | "u64" | "u128" | "i16" | "i32" | "i64" | "i128" | "f32" | "f64")
}

fn discarded_buffer(view: &View, call: u32, loop_node: u32) -> bool {
    let Some(&arg) = arguments(view, call).last() else { return false };
    if view.kind(arg) != "reference_expression" {
        return false;
    }
    let Some(&value) = view.children(arg).last() else { return false };
    match view.kind(value) {
        "identifier" => view.bindings().resolve(value).is_some_and(|binding| binding.holder > loop_node),
        "call_expression" | "macro_invocation" | "array_expression" => true,
        _ => false,
    }
}

fn unsafe_io(view: &View, call: u32, loop_node: u32) -> bool {
    if view.kind(call) != "call_expression" || receiver(view, call).is_none() {
        return false;
    }
    match callee(view, call) {
        Some("read_exact" | "read_to_end" | "read_to_string" | "read_line" | "write_all") => true,
        Some("read_until" | "write_all_buf") => discarded_buffer(view, call, loop_node),
        Some(method) => numeric_read(method),
        None => false,
    }
}

fn exits(view: &View, node: u32) -> bool {
    let children = view.children(node);
    match view.kind(node) {
        "return_expression" | "break_expression" => true,
        "block" | "expression_statement" | "else_clause" | "parenthesized_expression" =>
            children.iter().any(|&inner| exits(view, inner)),
        "if_expression" => ["consequence", "alternative"].iter()
            .all(|key| view.field(node, key).is_some_and(|inner| exits(view, inner))),
        "match_expression" => view.field(node, "body").is_some_and(|body| {
            view.children(body).iter().all(|&arm| view.field(arm, "value").is_some_and(|value| exits(view, value)))
        }),
        _ => false,
    }
}

fn one_shot(view: &View, mut at: u32, loop_node: u32) -> bool {
    while let Some(parent) = view.parent(at) {
        if parent == loop_node {
            break;
        }
        match view.kind(parent) {
            "return_expression" | "break_expression" => return true,
            "block" => {
                let statements = view.children(parent);
                let after = statements.partition_point(|&id| id <= at);
                for &next in &statements[after..] {
                    if exits(view, next) {
                        return true;
                    }
                    if view.below(next).any(|id| view.kind(id) == "continue_expression") {
                        return false;
                    }
                }
            }
            _ => {}
        }
        at = parent;
    }
    false
}

fn repeats(view: &View, branch: u32) -> bool {
    let Some(future) = view.field(branch, "future") else { return false };
    let Some(handler) = view.field(branch, "value") else { return false };
    if view.field(branch, "condition").is_some_and(|guard| view.text(guard) == "false") {
        return false;
    }
    let cancellation = matches!(callee(view, future), Some("cancelled" | "cancelled_owned"));
    let propagates = view.below(handler).any(|id| view.kind(id) == "try_expression");
    !exits(view, handler) && !(cancellation && propagates)
}

fn check(view: &View, tree: u32, loop_node: u32, rule: &str, out: &mut Vec<Finding>) {
    let branches = view.children(tree);
    let continuing = branches.iter().filter(|&&branch| repeats(view, branch)).count();
    for &branch in branches {
        let Some(future) = view.field(branch, "future") else { continue };
        if continuing <= usize::from(repeats(view, branch)) || !unsafe_io(view, future, loop_node) {
            continue;
        }
        if view.field(branch, "condition").is_some_and(|guard| view.text(guard) == "false") {
            continue;
        }
        let method = callee(view, future).unwrap_or_default();
        let message = format!(
            "Another branch can cancel `{method}` partway through the transfer and restart it. \
             Keep the future across iterations or use framed I/O."
        );
        report(view, future, rule, message, out);
    }
}

impl crate::engine::FileRule for CancelledIo {
    fn id(&self) -> &'static str {
        "no-cancelled-loop-io"
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("select") {
            return;
        }
        let view = View::of(file);
        let model = Model::of(file);
        for tree in view.all().filter(|&id| view.kind(id) == "token_tree") {
            if !view.children(tree).first().is_some_and(|&id| view.kind(id) == "select_branch") {
                continue;
            }
            let Some(call) = view.parent(tree) else { continue };
            if path(&view, &model, call).as_deref() != Some("tokio::select") || in_test(&view, call) {
                continue;
            }
            let Some(context) = view.bindings().in_loop(call) else { continue };
            if !one_shot(&view, call, context.node) {
                check(&view, tree, context.node, self.id(), out);
            }
        }
    }
}
