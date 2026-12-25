use super::few::{after_a_lookup, few, given_few, lent};
use super::{Pass, SCANS, WALKS, fixed, keyed};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::methods;
use crate::rust::rules::per_item::graph::{Site, declared, declared_twice};
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::per_item::shape::{self, per_element};
use crate::rust::rules::support::{
    View, arguments, bound, bound_within, callee, calls, collection, in_test, outer_function, reads, receiver,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

const CHANGES: &[&str] = &[
    "push",
    "insert",
    "extend",
    "append",
    "remove",
    "swap",
    "swap_remove",
    "pop",
    "retain",
    "clear",
    "truncate",
    "drain",
    "sort",
    "sort_by",
    "sort_by_key",
    "reverse",
];
const ADDS: &[&str] = &["push", "extend", "append"];

#[derive(PartialEq)]
pub(super) enum List {
    Own(String),
    Given(usize),
}

pub(super) struct Search {
    pub(super) function: String,
    pub(super) list: List,
    key: usize,
    name: String,
    line: usize,
    column: usize,
}

struct Call {
    target: String,
    walked: String,
    varying: Vec<usize>,
    kept: Vec<usize>,
    on_kept: bool,
    changed: Vec<String>,
    text: String,
    line: usize,
}

#[derive(Default)]
pub struct Found {
    facts: Arc<methods::Facts>,
    declared: Vec<String>,
    searches: Vec<Search>,
    calls: Vec<Call>,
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

fn grows(view: &View, function: u32, list: &List) -> bool {
    let List::Given(at) = list else { return false };
    let parameters = view
        .field(function, "parameters")
        .map(|list| view.children(list).to_vec())
        .unwrap_or_default();
    let mut given = parameters.into_iter().filter(|one| view.kind(*one) == "parameter");
    given
        .nth(*at)
        .and_then(|one| view.field(one, "type"))
        .is_some_and(|kind| view.text(kind).starts_with("&mut "))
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

fn moves(name: &str) -> bool {
    CHANGES.contains(&name) && !ADDS.contains(&name)
}

fn search(view: &View, scan: u32) -> Option<Search> {
    callee(view, scan).filter(|name| SCANS.contains(name) && !after_a_lookup(view, scan))?;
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
    let tests = required(view, view.field(test, "body")?);
    let key = given.iter().position(|name| {
        let own = name.as_ref().map(std::slice::from_ref);
        own.is_some_and(|own| tests.iter().any(|test| keyed(view, *test, &scanned, own)))
    })?;
    if list == List::Given(key) || shifts(view, function, &list) || grows(view, function, &list) {
        return None;
    }
    let (line, column) = view.place(&view.file.text, view.nodes[scan as usize].start);
    let name = collection(view, receiver(view, walk)?).to_string();
    Some(Search {
        function: declared(view, function)?,
        list,
        key,
        name,
        line,
        column,
    })
}

fn root(view: &View, node: u32) -> u32 {
    let mut at = node;
    loop {
        let inner = match view.kind(at) {
            "field_expression" => view.field(at, "value"),
            "call_expression" => receiver(view, at),
            "reference_expression" => view.field(at, "value"),
            "parenthesized_expression" | "try_expression" | "await_expression" => view.children(at).first().copied(),
            _ => None,
        };
        match inner {
            Some(inner) => at = inner,
            None => return at,
        }
    }
}

fn kept(view: &View, pass: &Pass, node: u32) -> bool {
    let root = root(view, node);
    let same = match view.kind(root) {
        "self" => true,
        "identifier" => !fixed(view, root) && !bound_within(view, pass.body, root, view.text(root)),
        _ => false,
    };
    same && !pass.element.iter().any(|name| reads(view, node, name))
}

fn last_name(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text).trim()
}

fn changed(view: &View, pass: &Pass) -> Vec<String> {
    let changes = calls(view, pass.body).into_iter();
    let changes = changes.filter(|call| callee(view, *call).is_some_and(|name| CHANGES.contains(&name)));
    let assigned = view
        .below(pass.body)
        .filter(|node| view.kind(*node) == "assignment_expression");
    let assigned = assigned.filter_map(|node| view.field(node, "left"));
    let assigned = assigned.filter(|left| view.kind(*left) == "index_expression");
    let assigned = assigned.filter_map(|left| view.children(left).first().copied());
    let changed = changes.filter_map(|call| receiver(view, call)).chain(assigned);
    changed.map(|on| last_name(view.text(on)).to_string()).collect()
}

fn walks_many(view: &View, pass: &Pass) -> bool {
    let Some(around) = view.parent(pass.body).filter(|_| !pass.fixed && !given_few(view, pass)) else {
        return false;
    };
    if view.kind(around) == "for_expression" {
        return view
            .field(around, "value")
            .is_some_and(|over| !shape::fixed(view, over));
    }
    let call = view.parent(around).and_then(|list| view.parent(list));
    call.is_some_and(|call| per_element(view, call, around))
}

fn calls_in(view: &View, pass: &Pass, found: &mut Vec<Call>) {
    let (changed, lent) = (changed(view, pass), lent(view, pass.body));
    for call in calls(view, pass.body) {
        let same = |node: u32| {
            let name = collection(view, node);
            let left = changed.iter().any(|one| one == last_name(name));
            let lent = lent
                .iter()
                .any(|(to, list)| *list == name && Some(*to) != callee(view, call));
            name != pass.walked && !left && !lent && kept(view, pass, node)
        };
        let given = arguments(view, call);
        let varies = |node: &u32| pass.element.iter().any(|name| reads(view, *node, name));
        if !given.iter().any(varies) {
            continue;
        }
        let Some(target) = methods::called(view, call) else {
            continue;
        };
        let at = |test: &dyn Fn(&u32) -> bool| (0..given.len()).filter(|at| test(&given[*at])).collect();
        let site = Site::called(view, call);
        found.push(Call {
            target,
            walked: pass.walked.clone(),
            varying: at(&varies),
            kept: at(&|node| same(*node)),
            on_kept: receiver(view, call).is_some_and(|on| kept(view, pass, on)),
            changed: changed.clone(),
            text: site.text,
            line: site.line,
        });
    }
}

pub fn read(view: &View, file: &SourceFile, passes: &[Pass]) -> Found {
    let mut found = Found {
        facts: methods::Facts::of(file),
        ..Found::default()
    };
    if skipped_file(file) {
        return found;
    }
    let functions = view
        .all()
        .filter(|node| view.kind(*node) == "function_item" && !in_test(view, *node));
    found.declared = functions.filter_map(|function| declared(view, function)).collect();
    let scans = view
        .all()
        .filter(|node| view.kind(*node) == "call_expression" && !in_test(view, *node));
    found.searches = scans.filter_map(|scan| search(view, scan)).collect();
    for pass in passes.iter().filter(|pass| walks_many(view, pass)) {
        calls_in(view, pass, &mut found.calls);
    }
    found
}

fn fits(search: &Search, call: &Call) -> bool {
    let list = match &search.list {
        List::Own(field) => call.on_kept && !call.changed.contains(field),
        List::Given(at) => call.kept.contains(at),
    };
    list && call.varying.contains(&search.key)
}

fn message(search: &Search, call: &Call, from: &str) -> String {
    let name = from.rsplit(['/', '\\']).next().unwrap_or_default();
    let build = match &search.list {
        List::Own(_) => "keep a `HashMap` by that key beside the list and look it up",
        List::Given(_) => "build a `HashMap` from that key once before the loop and look it up",
    };
    format!(
        "`{}` is scanned by a key on every call, and `{}` calls it for every element of `{}` ({name}:{}): {build}.",
        search.name, call.text, call.walked, call.line
    )
}

pub fn finish(files: &BTreeMap<String, Found>, id: &str, out: &mut Vec<Finding>) {
    let index = methods::Index::of(files.values().map(|file| &file.facts));
    let twice = declared_twice(files.values().flat_map(|file| &file.declared));
    let mut calls: HashMap<String, Vec<(&str, &Call)>> = HashMap::new();
    for (path, file) in files {
        for call in &file.calls {
            if let Some(target) = index.resolve(&call.target).filter(|target| !twice.contains(target)) {
                calls.entry(target).or_default().push((path, call));
            }
        }
    }
    let mut seen = HashSet::new();
    for (path, file) in files {
        for search in file.searches.iter().filter(|search| !few(&index, search)) {
            let called = calls
                .get(&search.function)
                .into_iter()
                .flatten()
                .find(|(_, call)| fits(search, call));
            let Some((from, call)) = called.filter(|_| seen.insert((path, search.line, search.column))) else {
                continue;
            };
            out.push(Finding {
                file: path.clone(),
                line: search.line,
                column: search.column,
                rule: id.to_string(),
                message: message(search, call, from),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
}
