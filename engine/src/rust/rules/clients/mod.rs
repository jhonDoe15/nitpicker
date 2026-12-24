mod context;
mod site;
#[cfg(test)]
mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::graph::{called, called_in_file, declared_twice};
use crate::rust::rules::per_item::shape::deferred::{once, skipped_file};
use crate::rust::rules::support::{View, in_test, outer_function};
use context::Repeat;
use site::{Creation, Fate};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

pub const ID: &str = "no-http-client-per-call";

#[derive(Clone)]
struct Function {
    keys: Vec<String>,
    name: String,
    method: bool,
    plain: bool,
}

struct Call {
    target: String,
    repeat: Option<Repeat>,
    from: Function,
    used: bool,
}

struct Site {
    line: usize,
    column: usize,
    path: String,
    shortcut: bool,
    fate: Fate,
    repeat: Option<Repeat>,
    within: Function,
    built_once_for_its_loop: bool,
}

#[derive(Default)]
struct PerFile {
    sites: Vec<Site>,
    calls: Vec<Call>,
    handlers: Vec<String>,
    functions: Vec<Function>,
}

#[derive(Default)]
pub struct HttpClientPerCall(Mutex<BTreeMap<String, PerFile>>);

fn function(view: &View, node: u32) -> Function {
    let Some(item) = outer_function(view, node) else {
        return Function { keys: Vec::new(), name: String::new(), method: false, plain: false };
    };
    Function {
        keys: context::keys(view, item),
        name: context::name_of(view, item).to_string(),
        method: context::serving_method(view, item),
        plain: !context::set_up(view, item) && !context::borrows_self(view, item),
    }
}

fn site(view: &View, creation: &Creation) -> Site {
    let (line, column) = view.place(&view.file.text, view.nodes[creation.node as usize].start);
    let bindings = view.bindings();
    let looped = creation.binding.is_some_and(|binding| {
        site::uses(view, &bindings, binding).into_iter().any(|used| context::repeated(view, used).is_some())
    });
    Site {
        line,
        column,
        path: creation.path.clone(),
        shortcut: creation.shortcut,
        fate: creation.fate,
        repeat: context::repeated(view, creation.node),
        within: function(view, creation.node),
        built_once_for_its_loop: looped,
    }
}

fn read(view: &View, found: &mut PerFile) {
    let bindings = view.bindings();
    for node in view.all() {
        if view.kind(node) == "function_item" {
            if !in_test(view, node) {
                found.functions.push(function(view, node));
            }
            if context::actix_handler(view, node) {
                found.handlers.extend(context::keys(view, node));
            }
            continue;
        }
        if view.kind(node) != "call_expression" || in_test(view, node) {
            continue;
        }
        found.handlers.extend(context::registered(view, node));
        if let Some(creation) = site::creation(view, &bindings, node).filter(|_| !once(view, node)) {
            found.sites.push(site(view, &creation));
        }
        if let Some(target) = called_in_file(view, node).or_else(|| called(view, node)) {
            let used = site::fate(view, &bindings, node).0 == Fate::Used;
            let from = function(view, node);
            found.calls.push(Call { target, repeat: context::repeated(view, node), from, used });
        }
    }
}

fn kept_apart(path: &str) -> &'static str {
    if path.starts_with("ureq::") { "a `ureq::Agent`" } else { "a `reqwest::Client`" }
}

fn message(site: &Site, reason: &str) -> String {
    let build = if site.shortcut { kept_apart(&site.path) } else { "the client" };
    format!(
        "`{}` builds a client {reason}, so every request opens a new connection and repeats the TLS handshake. Build \
         {build} once, keep it in a field, the application state or a `LazyLock`, and use that one.",
        site.path
    )
}

fn looping(repeat: Repeat) -> &'static str {
    match repeat {
        Repeat::Loop => "on every pass of the loop",
        Repeat::Item => "on every item",
    }
}

struct Project<'p> {
    handlers: HashSet<&'p String>,
    calls: HashMap<&'p String, Vec<&'p Call>>,
}

impl Project<'_> {
    fn handles(&self, function: &Function) -> bool {
        function.keys.iter().any(|key| self.handlers.contains(key))
    }

    fn serving(&self, function: &Function) -> Option<String> {
        if self.handles(function) {
            return Some(format!("to the handler `{}`", function.name));
        }
        function.method.then(|| format!("of the method `{}`", function.name))
    }

    fn caller(&self, site: &Site) -> Option<String> {
        let calls = site.within.keys.iter().flat_map(|key| self.calls.get(key)).flatten();
        let mut reasons = calls.filter(|call| site.fate == Fate::Used || call.used).filter_map(|call| {
            let by = match call.repeat {
                Some(_) => Some("a loop".to_string()),
                None if self.handles(&call.from) => Some(format!("the handler `{}`", call.from.name)),
                None => call.from.method.then(|| format!("the method `{}`", call.from.name)),
            };
            by.map(|by| format!("on every call of `{}`, which {by} calls", site.within.name))
        });
        reasons.next()
    }

    fn reason(&self, site: &Site) -> Option<String> {
        if site.fate == Fate::Kept {
            return None;
        }
        if let Some(repeat) = site.repeat {
            return (site.fate == Fate::Used).then(|| looping(repeat).to_string());
        }
        if site.fate == Fate::Used {
            if self.handles(&site.within) {
                return Some(format!("on every request to the handler `{}`", site.within.name));
            }
            if site.within.method {
                return (!site.built_once_for_its_loop)
                    .then(|| format!("on every call of the method `{}`", site.within.name));
            }
        }
        self.caller(site).filter(|_| site.within.plain || site.fate == Fate::Returned)
    }
}

impl FileRule for HttpClientPerCall {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        if skipped_file(file) {
            return;
        }
        let view = View::of(file);
        let mut found = PerFile::default();
        read(&view, &mut found);
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), found);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self.0.lock().map(|mut files| std::mem::take(&mut *files)).unwrap_or_default();
        let functions: HashSet<(&String, &String)> = files
            .iter()
            .flat_map(|(path, file)| {
                file.functions.iter().flat_map(move |one| one.keys.iter().map(move |key| (key, path)))
            })
            .collect();
        let twice = declared_twice(functions.iter().map(|(key, _)| *key));
        let mut calls: HashMap<&String, Vec<&Call>> = HashMap::new();
        for call in files.values().flat_map(|file| &file.calls).filter(|call| !twice.contains(&call.target)) {
            calls.entry(&call.target).or_default().push(call);
        }
        let project = Project { handlers: files.values().flat_map(|file| &file.handlers).collect(), calls };
        for (path, file) in &files {
            for site in &file.sites {
                let Some(reason) = project.reason(site) else { continue };
                out.push(Finding {
                    file: path.clone(),
                    line: site.line,
                    column: site.column,
                    rule: ID.to_string(),
                    message: message(site, &reason),
                    symbol: None,
                    priority: None,
                    arguments: None,
                    end: None,
                });
            }
        }
    }
}
