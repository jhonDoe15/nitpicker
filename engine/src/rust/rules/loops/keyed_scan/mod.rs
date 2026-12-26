//! `no-repeated-keyed-scan` (#2210): inside a loop over one collection, a scan of another collection that looks for
//! the entry whose key equals a key of the element: one map lookup after an index is built once.
mod changes;
mod during;
mod few;
mod searched;
#[cfg(test)]
mod tests;

use super::passes::optional::holds_one;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{
    LOOPS, PER_ELEMENT, View, arguments, bound, bound_within, callee, calls, collection, in_test, reads, receiver,
    report,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub const ID: &str = "no-repeated-keyed-scan";
const SCANS: &[&str] = &[
    "find",
    "position",
    "rposition",
    "any",
    "all",
    "filter",
    "find_map",
    "filter_map",
];
const WALKS: &[&str] = &["iter", "iter_mut", "into_iter"];
const ADAPTERS: &[&str] = &[
    "iter",
    "iter_mut",
    "into_iter",
    "copied",
    "cloned",
    "enumerate",
    "filter",
    "map",
    "rev",
    "chain",
    "zip",
    "values",
    "keys",
];

#[derive(Default)]
pub struct RepeatedKeyedScan(Mutex<BTreeMap<String, searched::Found>>);

/// A loop or per-element callback: its body, the names it binds per element, and the collection it walks.
struct Pass {
    body: u32,
    element: Vec<String>,
    walked: String,
    /// Whether the pass walks a constant or a literal list, whose few elements make the scans cheap.
    fixed: bool,
}

/// Whether a collection is a constant (`NAMES`, `kinds::ALL`), a literal list, a slice of a list, or made by a call
/// per use (`take(2)` included).
fn fixed(view: &View, collection: u32) -> bool {
    let mut at = collection;
    while matches!(view.kind(at), "reference_expression" | "parenthesized_expression") {
        match view.children(at).last() {
            Some(inner) => at = *inner,
            None => break,
        }
    }
    let last = view.text(at).rsplit("::").next().unwrap_or_default();
    let constant = matches!(view.kind(at), "identifier" | "scoped_identifier")
        && last
            .chars()
            .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    constant
        || matches!(
            view.kind(at),
            "array_expression" | "call_expression" | "macro_invocation" | "index_expression"
        )
}

/// The collection under a chain of iterator calls: `xs` of `xs.iter().filter(..).enumerate()`.
fn walked_source(view: &View, value: u32) -> u32 {
    let mut at = value;
    while view.kind(at) == "call_expression" {
        let Some(inner) = receiver(view, at) else { break };
        if !callee(view, at).is_some_and(|name| ADAPTERS.contains(&name)) {
            break;
        }
        at = inner;
    }
    at
}

fn pass(view: &View, node: u32) -> Option<Pass> {
    if view.kind(node) == "for_expression" {
        let element = bound(view, view.field(node, "pattern")?);
        let value = view.field(node, "value")?;
        let walked = collection(view, value).to_string();
        return Some(Pass {
            body: view.field(node, "body")?,
            element,
            walked,
            fixed: fixed(view, walked_source(view, value)),
        });
    }
    if view.kind(node) != "closure_expression" {
        return None;
    }
    let call = view
        .parent(node)
        .filter(|list| view.kind(*list) == "arguments")
        .and_then(|list| view.parent(list))?;
    callee(view, call).filter(|name| PER_ELEMENT.contains(name))?;
    let element = bound(view, view.field(node, "parameters")?);
    let on = receiver(view, call).filter(|on| !holds_one(view, *on))?;
    let walked = collection(view, on).to_string();
    Some(Pass {
        body: view.field(node, "body")?,
        element,
        walked,
        fixed: fixed(view, walked_source(view, on)),
    })
}

/// Whether one side of `==` is a key of the scan's parameter (a field or method of it) and the other reads only the
/// element.
fn keyed(view: &View, test: u32, scanned: &[String], element: &[String]) -> bool {
    let side = |side: u32, own: &[String], other: &[String]| {
        own.iter().any(|name| reads(view, side, name)) && !other.iter().any(|name| reads(view, side, name))
    };
    let key = |side: u32| matches!(view.kind(side), "field_expression" | "call_expression");
    view.below(test).any(|node| {
        if view.kind(node) != "binary_expression" || view.marks(node) != "==" {
            return false;
        }
        let (Some(left), Some(right)) = (view.field(node, "left"), view.field(node, "right")) else {
            return false;
        };
        side(left, scanned, element) && key(left) && side(right, element, scanned)
            || side(right, scanned, element) && key(right) && side(left, element, scanned)
    })
}

fn check_pass(view: &View, pass: &Pass, out: &mut Vec<Finding>) {
    for scan in calls(view, pass.body) {
        if !callee(view, scan).is_some_and(|name| SCANS.contains(&name)) {
            continue;
        }
        let Some(walk_call) = receiver(view, scan).filter(|on| {
            view.kind(*on) == "call_expression" && callee(view, *on).is_some_and(|name| WALKS.contains(&name))
        }) else {
            continue;
        };
        let Some(source) = receiver(view, walk_call) else {
            continue;
        };
        let scanned_name = collection(view, source);
        if scanned_name == pass.walked
            || fixed(view, source)
            || pass.fixed
            || pass.element.iter().any(|name| reads(view, source, name))
            || view.kind(source) == "identifier" && bound_within(view, pass.body, source, scanned_name)
        {
            continue;
        }
        let Some(test) = arguments(view, scan)
            .into_iter()
            .next()
            .filter(|test| view.kind(*test) == "closure_expression")
        else {
            continue;
        };
        let Some(parameters) = view.field(test, "parameters") else {
            continue;
        };
        let scanned = bound(view, parameters);
        let finds = |body: u32| {
            if callee(view, scan) != Some("all") {
                return keyed(view, body, &scanned, &pass.element);
            }
            let mut denied = view
                .below(body)
                .filter(|node| view.kind(*node) == "unary_expression" && view.text(*node).starts_with('!'));
            denied.any(|node| keyed(view, node, &scanned, &pass.element))
        };
        if !view.field(test, "body").is_some_and(finds) {
            continue;
        }
        let message = format!(
            "`{scanned_name}` is scanned for every element of `{}` by a key of the element: build a `HashMap` from \
                that key once before the loop and look it up.",
            pass.walked
        );
        report(view, scan, ID, message, out);
    }
}

impl crate::engine::FileRule for RepeatedKeyedScan {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let opens = |node: &u32| {
            (LOOPS.contains(&view.kind(*node)) || view.kind(*node) == "closure_expression") && !in_test(&view, *node)
        };
        let passes: Vec<Pass> = view.all().filter(opens).filter_map(|node| pass(&view, node)).collect();
        let mut seen = std::collections::HashSet::new();
        let searched = searched::read(&view, file, &passes);
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), searched);
        }
        for found in passes {
            let mut each = Vec::new();
            check_pass(&view, &found, &mut each);
            out.extend(
                each.into_iter()
                    .filter(|finding| seen.insert((finding.line, finding.column))),
            );
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self
            .0
            .lock()
            .map(|mut files| std::mem::take(&mut *files))
            .unwrap_or_default();
        searched::finish(&files, ID, out);
    }
}
