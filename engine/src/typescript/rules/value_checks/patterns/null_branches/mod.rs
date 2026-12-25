//! `no-null-branch-fall-through`.
mod calls;
mod targets;
mod uses;

pub use calls::{callee_name, is_leaving_call, throwing_names};

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use calls::branch_facts;
use targets::{is_shared_key, null_target};
use uses::{UseScan, first_use, use_text};

const RULE: &str = "no-null-branch-fall-through";

fn following_statements(node: Node) -> Vec<Node> {
    let Some(parent) = node.parent() else { return Vec::new() };
    let list = match parent.kind() {
        "BlockStatement" | "Program" | "StaticBlock" | "TSModuleBlock" => parent.nodes("body"),
        "SwitchCase" => parent.nodes("consequent"),
        _ => Vec::new(),
    };
    let at = list.iter().position(|item| *item == node).map_or(0, |at| at + 1);
    list[at..].to_vec()
}

pub fn no_null_branch_fall_through(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let source = context.file.text;
    let throwers = throwing_names(view.program());
    let mut findings = Vec::new();
    for node in view.nodes().filter(|node| node.is("IfStatement")) {
        let (Some(test), Some(consequent)) = (node.node("test"), node.node("consequent")) else {
            continue;
        };
        if node.node("alternate").is_some() {
            continue;
        }
        let Some(key) = null_target(test) else { continue };
        let facts = branch_facts(consequent, &key, source, &throwers);
        let shared = is_shared_key(&key, node, scopes);
        if !facts.acts || facts.leaves || (shared && facts.initialises) {
            continue;
        }
        let scan = UseScan {
            key: &key,
            callees: &facts.callees,
            source,
        };
        if let Some(used) = first_use(&following_statements(node), &scan) {
            let text = use_text(used, source);
            let message = format!(
                "The null branch handles `{key}` and then falls through to `{text}`, which uses `{key}`; add `return` (or an `else`) so the null case is handled once."
            );
            findings.push((test.start(), test.end(), message));
        }
    }
    for (start, end, message) in findings {
        context.report_range(RULE, start, Some(end), message);
    }
}
