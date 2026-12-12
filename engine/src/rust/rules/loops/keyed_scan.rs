//! `no-repeated-keyed-scan` (#2210): inside a loop over one collection, a scan of another collection that looks for
//! the entry whose key equals a key of the element: one map lookup after an index is built once.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, parent, walk};
use crate::rust::rules::support::{LOOPS, PER_ELEMENT, arguments, bound, callee, calls, collection, in_test, origin, Origin, reads, receiver, report};
use tree_sitter::Node;

pub const ID: &str = "no-repeated-keyed-scan";
const SCANS: &[&str] = &["find", "position", "rposition", "any", "all", "filter", "find_map", "filter_map"];
const WALKS: &[&str] = &["iter", "iter_mut", "into_iter"];
const ADAPTERS: &[&str] = &["iter", "iter_mut", "into_iter", "copied", "cloned", "enumerate", "filter", "map", "rev", "chain", "zip", "values", "keys"];

pub struct RepeatedKeyedScan;

/// A loop or per-element callback: its body, the names it binds per element, and the collection it walks.
struct Pass<'t> {
    body: Node<'t>,
    element: Vec<String>,
    walked: String,
    /// Whether the pass walks a constant or a literal list, whose few elements make the scans cheap.
    fixed: bool,
}

/// Whether a collection is a constant (`NAMES`, `kinds::ALL`), a literal list, a slice of a list, or made by a call
/// per use (`take(2)` included).
fn fixed(file: &SourceFile, collection: Node) -> bool {
    let mut at = collection;
    while matches!(at.kind(), "reference_expression" | "parenthesized_expression") {
        match at.named_child(at.named_child_count().saturating_sub(1) as u32) {
            Some(inner) => at = inner,
            None => break,
        }
    }
    let last = file.text_of(at).rsplit("::").next().unwrap_or_default();
    let constant = matches!(at.kind(), "identifier" | "scoped_identifier") && last.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    constant || matches!(at.kind(), "array_expression" | "call_expression" | "macro_invocation" | "index_expression")
}

/// The collection under a chain of iterator calls: `xs` of `xs.iter().filter(..).enumerate()`.
fn walked_source<'t>(file: &SourceFile, value: Node<'t>) -> Option<Node<'t>> {
    let mut at = value;
    while at.kind() == "call_expression" {
        let Some(inner) = receiver(at) else { break };
        if !callee(file, at).is_some_and(|name| ADAPTERS.contains(&name)) {
            break;
        }
        at = inner;
    }
    Some(at)
}

fn pass<'t>(file: &SourceFile, node: Node<'t>) -> Option<Pass<'t>> {
    if node.kind() == "for_expression" {
        let element = bound(file, node.child_by_field_name("pattern")?);
        let value = node.child_by_field_name("value")?;
        let walked = collection(file, value).to_string();
        let source = walked_source(file, value);
        return Some(Pass { body: node.child_by_field_name("body")?, element, walked, fixed: source.is_some_and(|source| fixed(file, source)) });
    }
    if node.kind() != "closure_expression" {
        return None;
    }
    let call = parent(node).filter(|list| list.kind() == "arguments").and_then(parent)?;
    callee(file, call).filter(|name| PER_ELEMENT.contains(name))?;
    let element = bound(file, node.child_by_field_name("parameters")?);
    let on = receiver(call)?;
    let walked = collection(file, on).to_string();
    let source = walked_source(file, on);
    Some(Pass { body: node.child_by_field_name("body")?, element, walked, fixed: source.is_some_and(|source| fixed(file, source)) })
}

/// Whether one side of `==` is a key of the scan's parameter (a field or method of it) and the other reads only the
/// element.
fn keyed(file: &SourceFile, test: Node, scanned: &[String], element: &[String]) -> bool {
    let mut found = false;
    walk(test, |node| {
        if node.kind() != "binary_expression" || node.child_by_field_name("operator").is_none_or(|operator| file.text_of(operator) != "==") {
            return;
        }
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return };
        let side = |side: Node, own: &[String], other: &[String]| own.iter().any(|name| reads(file, side, name)) && !other.iter().any(|name| reads(file, side, name));
        let key = |side: Node| matches!(side.kind(), "field_expression" | "call_expression");
        found |= side(left, scanned, element) && key(left) && side(right, element, scanned) || side(right, scanned, element) && key(right) && side(left, element, scanned);
    });
    found
}

/// Whether a name is bound inside the pass, so it may change per element.
fn bound_inside(file: &SourceFile, pass: &Pass, at: Node, name: &str) -> bool {
    match origin(file, at, name) {
        Origin::Value(value) => value.start_byte() >= pass.body.start_byte() && value.end_byte() <= pass.body.end_byte(),
        _ => false,
    }
}

fn check_pass(file: &SourceFile, pass: &Pass, out: &mut Vec<Finding>) {
    for scan in calls(pass.body) {
        if !callee(file, scan).is_some_and(|name| SCANS.contains(&name)) {
            continue;
        }
        let Some(walk_call) = receiver(scan).filter(|on| on.kind() == "call_expression" && callee(file, *on).is_some_and(|name| WALKS.contains(&name))) else { continue };
        let Some(source) = receiver(walk_call) else { continue };
        let scanned_name = collection(file, source);
        if scanned_name == pass.walked || fixed(file, source) || pass.fixed || pass.element.iter().any(|name| reads(file, source, name)) || source.kind() == "identifier" && bound_inside(file, pass, source, scanned_name) {
            continue;
        }
        let Some(test) = arguments(scan).into_iter().next().filter(|test| test.kind() == "closure_expression") else { continue };
        let Some(parameters) = test.child_by_field_name("parameters") else { continue };
        let scanned = bound(file, parameters);
        if !test.child_by_field_name("body").is_some_and(|body| keyed(file, body, &scanned, &pass.element)) {
            continue;
        }
        let message = format!(
            "`{scanned_name}` is scanned for every element of `{}` by a key of the element: build a `HashMap` from that key once before the loop and look it up.",
            pass.walked
        );
        report(file, scan, ID, message, out);
    }
}

impl crate::engine::FileRule for RepeatedKeyedScan {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let mut passes = Vec::new();
        walk(file.tree.root_node(), |node| {
            if (LOOPS.contains(&node.kind()) || node.kind() == "closure_expression") && !in_test(file, node) {
                if let Some(found) = pass(file, node) {
                    passes.push(found);
                }
            }
        });
        let mut seen = std::collections::HashSet::new();
        for found in passes {
            let mut each = Vec::new();
            check_pass(file, &found, &mut each);
            out.extend(each.into_iter().filter(|finding| seen.insert((finding.line, finding.column))));
        }
    }
}
