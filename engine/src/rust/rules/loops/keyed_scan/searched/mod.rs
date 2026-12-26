mod judge;
#[cfg(test)]
mod tests;

pub use judge::finish;

use super::changes::{Change, changed, changes_itself, last_name, moved, moves};
use super::during::{kept, walks_many};
use super::few::{after_a_lookup, lent, only_when_missed, small};
use super::{Pass, SCANS, WALKS, keyed};
use crate::engine::source::SourceFile;
use crate::rust::rules::methods;
use crate::rust::rules::per_item::graph::{Site, declared};
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{
    View, arguments, bound, callee, calls, collection, in_test, outer_function, reads, receiver,
};
use std::sync::Arc;

#[derive(PartialEq)]
pub(super) enum List {
    Own(String),
    Given(usize),
}

pub(super) struct Search {
    pub(super) function: String,
    pub(super) list: List,
    keys: Vec<usize>,
    tested: Option<Vec<String>>,
    name: String,
    line: usize,
    column: usize,
}

struct Kept {
    at: usize,
    name: String,
    own: bool,
}

struct Call {
    target: String,
    walked: String,
    varying: Vec<usize>,
    kept: Vec<Kept>,
    owner: String,
    on_kept: bool,
    changed: Arc<Vec<Change>>,
    beside: Arc<Vec<String>>,
    text: String,
    line: usize,
}

#[derive(Default)]
pub struct Found {
    facts: Arc<methods::Facts>,
    declared: Vec<String>,
    searches: Vec<Search>,
    calls: Vec<Call>,
    changing: Vec<(String, Vec<Change>)>,
}

fn owner(function: &str) -> &str {
    function.rsplit_once("::").map_or("", |(owner, _)| owner)
}

fn parameters(view: &View, function: u32) -> Vec<Option<String>> {
    let Some(list) = view.field(function, "parameters") else {
        return Vec::new();
    };
    let all = view.children(list).iter().filter(|one| view.kind(**one) == "parameter");
    all.map(|one| {
        let pattern = view
            .field(*one, "pattern")
            .filter(|pattern| view.kind(*pattern) == "identifier")?;
        Some(view.text(pattern).to_string())
    })
    .collect()
}

fn list(view: &View, source: u32, given: &[Option<String>]) -> Option<List> {
    match view.kind(source) {
        "field_expression" if view.field(source, "value").is_some_and(|on| view.kind(on) == "self") => {
            Some(List::Own(view.text(view.field(source, "field")?).to_string()))
        }
        "identifier" => given
            .iter()
            .position(|name| name.as_deref() == Some(view.text(source)))
            .map(List::Given),
        _ => None,
    }
}

fn overlaps(view: &View, test: u32) -> bool {
    let written = arguments(view, test)
        .first()
        .is_some_and(|given| view.kind(*given) == "string_literal");
    !written && matches!(callee(view, test), Some("starts_with" | "ends_with"))
}

fn required(view: &View, test: u32) -> Vec<u32> {
    let (mut open, mut found) = (vec![test], Vec::new());
    while let Some(node) = open.pop() {
        match (view.kind(node), view.children(node)) {
            ("binary_expression", parts) if view.marks(node) == "&&" => open.extend(parts),
            ("binary_expression", _) if view.marks(node) == "==" => found.push(node),
            ("parenthesized_expression" | "block", [only]) => open.push(*only),
            ("call_expression", _) if matches!(callee(view, node), Some("then" | "then_some")) => {
                open.extend(receiver(view, node));
            }
            ("call_expression", _) if overlaps(view, node) => return Vec::new(),
            _ => {}
        }
    }
    found
}

fn grows_or_is_small(view: &View, function: u32, list: &List) -> bool {
    let List::Given(at) = list else { return false };
    let parameters = view
        .field(function, "parameters")
        .map(|list| view.children(list).to_vec())
        .unwrap_or_default();
    let mut given = parameters.into_iter().filter(|one| view.kind(*one) == "parameter");
    given
        .nth(*at)
        .and_then(|one| view.field(one, "type"))
        .is_some_and(|kind| view.text(kind).starts_with("&mut ") || small(view.text(kind)))
}

fn tested(view: &View, test: u32, scanned: &[String]) -> Option<Vec<String>> {
    let names = view
        .below(test)
        .filter(|node| view.kind(*node) == "identifier" && scanned.iter().any(|name| name == view.text(*node)));
    names
        .map(|name| {
            let read = view
                .parent(name)
                .filter(|part| view.kind(*part) == "field_expression")?;
            let called = view
                .parent(read)
                .is_some_and(|outer| view.field(outer, "function") == Some(read));
            let field = view.field(read, "field").filter(|_| !called)?;
            Some(view.text(field).to_string())
        })
        .collect()
}

fn shifts(view: &View, function: u32, list: &List) -> bool {
    let List::Own(field) = list else { return false };
    let shifting = calls(view, function)
        .into_iter()
        .filter(|call| callee(view, *call).is_some_and(moves));
    shifting
        .filter_map(|call| receiver(view, call))
        .any(|on| view.text(on) == format!("self.{field}"))
}

fn search(view: &View, scan: u32) -> Option<Search> {
    callee(view, scan).filter(|name| *name != "all" && SCANS.contains(name) && !after_a_lookup(view, scan))?;
    let walk = receiver(view, scan).filter(|on| view.kind(*on) == "call_expression")?;
    callee(view, walk).filter(|name| WALKS.contains(name))?;
    let test = arguments(view, scan)
        .into_iter()
        .next()
        .filter(|test| view.kind(*test) == "closure_expression")?;
    let function = outer_function(view, scan)?;
    let given = parameters(view, function);
    let list = list(view, receiver(view, walk)?, &given)?;
    let scanned = bound(view, view.field(test, "parameters")?);
    let body = view.field(test, "body")?;
    let tests = required(view, body);
    let is_key = |at: &usize| {
        let own = given[*at].as_ref().map(std::slice::from_ref);
        list != List::Given(*at) && own.is_some_and(|own| tests.iter().any(|test| keyed(view, *test, &scanned, own)))
    };
    let keys: Vec<usize> = (0..given.len()).filter(is_key).collect();
    let names: Vec<&str> = keys.iter().filter_map(|at| given[*at].as_deref()).collect();
    if keys.is_empty()
        || shifts(view, function, &list)
        || grows_or_is_small(view, function, &list)
        || only_when_missed(view, scan, &names)
    {
        return None;
    }
    let (line, column) = view.place(&view.file.text, view.nodes[scan as usize].start);
    let name = collection(view, receiver(view, walk)?).split_whitespace().collect();
    Some(Search {
        function: declared(view, function)?,
        list,
        keys,
        tested: tested(view, body, &scanned),
        name,
        line,
        column,
    })
}

fn calls_in(view: &View, pass: &Pass, found: &mut Vec<Call>) {
    let (moved, lent) = (moved(view, pass.body), lent(view, pass.body));
    let mut around = None;
    for call in calls(view, pass.body) {
        let same = |node: u32| {
            let name = collection(view, node);
            let lent = lent
                .iter()
                .any(|(to, list)| *list == name && Some(*to) != callee(view, call));
            name != pass.walked && !lent && kept(view, pass, &moved, node)
        };
        let given = arguments(view, call);
        let varies = |node: &u32| pass.element.iter().any(|name| reads(view, *node, name));
        if !given.iter().any(varies) {
            continue;
        }
        let Some(target) = methods::called(view, call) else {
            continue;
        };
        let same = given.iter().enumerate().filter(|(_, node)| same(**node));
        let (changed, beside) = around.get_or_insert_with(|| {
            let beside = calls(view, pass.body)
                .into_iter()
                .filter(|other| receiver(view, *other).is_some());
            let beside: Vec<String> = beside.filter_map(|other| methods::called(view, other)).collect();
            (Arc::new(changed(view, pass)), Arc::new(beside))
        });
        let site = Site::called(view, call);
        let around = outer_function(view, call).and_then(|function| declared(view, function));
        found.push(Call {
            target,
            walked: pass.walked.clone(),
            varying: (0..given.len()).filter(|at| varies(&given[*at])).collect(),
            kept: same
                .map(|(at, node)| {
                    let list = collection(view, *node);
                    let (name, own) = (last_name(list).to_string(), list.starts_with("self."));
                    Kept { at, name, own }
                })
                .collect(),
            owner: around.as_deref().map_or_default(owner).to_string(),
            on_kept: receiver(view, call).is_some_and(|on| kept(view, pass, &moved, on)),
            changed: changed.clone(),
            beside: beside.clone(),
            text: site.text,
            line: site.line,
        });
    }
}

pub fn read(view: &View, file: &SourceFile, passes: &[Pass]) -> Found {
    if skipped_file(file) {
        return Found::default();
    }
    let mut found = Found {
        facts: methods::Facts::of(file),
        ..Found::default()
    };
    let functions = view
        .all()
        .filter(|node| view.kind(*node) == "function_item" && !in_test(view, *node));
    for function in functions {
        let Some(name) = declared(view, function) else { continue };
        let changes = changes_itself(view, function);
        if !changes.is_empty() {
            found.changing.push((name.clone(), changes));
        }
        found.declared.push(name);
    }
    let scans = view
        .all()
        .filter(|node| view.kind(*node) == "call_expression" && !in_test(view, *node));
    found.searches = scans.filter_map(|scan| search(view, scan)).collect();
    for pass in passes.iter().filter(|pass| walks_many(view, pass)) {
        calls_in(view, pass, &mut found.calls);
    }
    found
}
