use crate::rust::rules::crates::{model_of, resolved, resolved_type, resolved_type_name};
use crate::rust::rules::support::{View, callee, in_test, outer_function, receiver};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

#[derive(Clone)]
pub struct Site {
    pub line: usize,
    pub column: usize,
    pub text: String,
}

impl Site {
    pub fn of(view: &View, node: u32) -> Site {
        let (line, column) = view.place(&view.file.text, view.nodes[node as usize].start);
        let text = view.text(node).split_whitespace().collect::<Vec<_>>().join(" ");
        let text = text.split('(').next().unwrap_or_default().to_string();
        Site { line, column, text }
    }
}

#[derive(Default)]
pub struct Facts {
    pub calls: Vec<(String, String)>,
    pub in_loops: Vec<(String, Site)>,
    pub marked: Vec<(String, Site)>,
    pub declared: Vec<String>,
}

impl Facts {
    pub fn declare(&mut self, view: &View) {
        let functions = view.all().filter(|node| view.kind(*node) == "function_item" && !in_test(view, *node));
        self.declared = functions.filter_map(|function| declared(view, function)).collect();
    }
}

fn unambiguous(mut files: BTreeMap<String, Facts>) -> BTreeMap<String, Facts> {
    let mut seen = HashSet::new();
    let mut twice = HashSet::new();
    for name in files.values().flat_map(|facts| &facts.declared) {
        if !seen.insert(name.clone()) {
            twice.insert(name.clone());
        }
    }
    for facts in files.values_mut() {
        facts.calls.retain(|(_, called)| !twice.contains(called));
        facts.in_loops.retain(|(called, _)| !twice.contains(called));
    }
    files
}

#[derive(Default)]
pub struct Graph(Mutex<BTreeMap<String, Facts>>);

impl Graph {
    pub fn add(&self, file: &str, facts: Facts) {
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.to_string(), facts);
        }
    }

    pub fn take(&self) -> BTreeMap<String, Facts> {
        unambiguous(self.0.lock().map(|mut files| std::mem::take(&mut *files)).unwrap_or_default())
    }
}

pub fn callers_of_marked(files: &BTreeMap<String, Facts>) -> HashMap<String, Site> {
    let mut reached: HashMap<String, Site> = HashMap::new();
    for facts in files.values() {
        for (function, site) in &facts.marked {
            reached.entry(function.clone()).or_insert_with(|| site.clone());
        }
    }
    let mut callers: HashMap<&str, Vec<&str>> = HashMap::new();
    for facts in files.values() {
        for (caller, called) in &facts.calls {
            callers.entry(called).or_default().push(caller);
        }
    }
    let mut waiting: Vec<String> = reached.keys().cloned().collect();
    waiting.sort();
    while let Some(function) = waiting.pop() {
        let site = reached[&function].clone();
        for caller in callers.get(function.as_str()).into_iter().flatten() {
            if !reached.contains_key(*caller) {
                reached.insert((*caller).to_string(), site.clone());
                waiting.push((*caller).to_string());
            }
        }
    }
    reached
}

pub fn called_from_loops(files: &BTreeMap<String, Facts>) -> HashMap<String, (String, Site)> {
    let mut calls: HashMap<&str, Vec<&str>> = HashMap::new();
    for facts in files.values() {
        for (caller, called) in &facts.calls {
            calls.entry(caller).or_default().push(called);
        }
    }
    let mut reached = HashMap::new();
    let mut waiting = Vec::new();
    for (file, facts) in files {
        for (called, site) in &facts.in_loops {
            waiting.push((called.clone(), (file.clone(), site.clone())));
        }
    }
    let mut seen = HashSet::new();
    while let Some((function, from)) = waiting.pop() {
        if !seen.insert(function.clone()) {
            continue;
        }
        for called in calls.get(function.as_str()).into_iter().flatten() {
            waiting.push(((*called).to_string(), from.clone()));
        }
        reached.insert(function, from);
    }
    reached
}

fn implemented(view: &View, node: u32) -> Option<String> {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        if view.kind(outer) == "impl_item" {
            let mut named = view.field(outer, "type")?;
            if view.kind(named) == "generic_type" {
                named = view.field(named, "type")?;
            }
            return resolved_type(view, &model_of(view.file), named);
        }
        at = view.parent(outer);
    }
    None
}

pub fn declared(view: &View, function: u32) -> Option<String> {
    let name = view.field(function, "name")?;
    let parent = view.parent(function).and_then(|list| view.parent(list));
    if parent.is_some_and(|outer| view.kind(outer) == "impl_item") {
        return implemented(view, function).map(|holder| format!("{holder}::{}", view.text(name)));
    }
    resolved_type_name(view, &model_of(view.file), name)
}

pub fn called(view: &View, call: u32) -> Option<String> {
    let function = view.field(call, "function")?;
    let text = view.text(function);
    let on_self = receiver(view, call).is_some_and(|on| view.text(on) == "self");
    if on_self || text.starts_with("Self::") {
        let holder = implemented(view, call)?;
        return Some(format!("{holder}::{}", callee(view, call)?));
    }
    let method = receiver(view, call).is_some();
    let wrapped = matches!(text, "Ok" | "Some" | "Err");
    if method || wrapped { None } else { resolved(view, call) }
}

#[derive(Default)]
pub struct Holders(HashMap<u32, Option<String>>);

impl Holders {
    pub fn of(&mut self, view: &View, node: u32) -> Option<String> {
        let function = outer_function(view, node)?;
        self.0.entry(function).or_insert_with(|| declared(view, function)).clone()
    }
}
