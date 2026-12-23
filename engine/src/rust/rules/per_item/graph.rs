use crate::rust::rules::crates::{model_of, resolved, resolved_type, resolved_type_name};
use crate::rust::rules::support::{View, callee, outer_function, receiver};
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
        self.0.lock().map(|mut files| std::mem::take(&mut *files)).unwrap_or_default()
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
    resolved(view, call)
}

pub fn holder(view: &View, node: u32) -> Option<String> {
    declared(view, outer_function(view, node)?)
}
