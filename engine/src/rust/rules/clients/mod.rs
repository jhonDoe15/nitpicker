mod callers;
mod context;
mod idle;
mod site;
#[cfg(test)]
mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::methods;
use crate::rust::rules::per_item::graph::declared_twice;
use crate::rust::rules::per_item::shape::deferred::{once, skipped_file, test_tooling};
use crate::rust::rules::support::{View, in_test, outer_function};
use callers::{MethodCall, Project};
use context::{Known, Repeat};
use site::{Creation, Fate};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

pub const ID: &str = "no-http-client-per-call";

#[derive(Clone)]
struct Function {
    keys: Vec<String>,
    name: String,
    method: bool,
    plain: bool,
    gives_up_self: bool,
    holder: String,
}

struct Call {
    target: String,
    repeat: Option<Repeat>,
    from: Function,
    used: bool,
    followed: bool,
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
    in_a_route: bool,
}

#[derive(Default)]
struct PerFile {
    facts: Arc<methods::Facts>,
    sites: Vec<Site>,
    calls: Vec<Call>,
    handlers: Vec<String>,
    functions: Vec<Function>,
    methods: Vec<MethodCall>,
    commands: Vec<String>,
}

#[derive(Default)]
pub struct HttpClientPerCall(Mutex<BTreeMap<String, PerFile>>);

struct Functions<'f> {
    known: Known<'f>,
    seen: HashMap<Option<u32>, Function>,
}

impl Functions<'_> {
    fn around(&mut self, view: &View, node: u32) -> Function {
        let item = outer_function(view, node);
        let known = &self.known;
        self.seen
            .entry(item)
            .or_insert_with(|| function(view, known, item))
            .clone()
    }
}

fn function(view: &View, known: &Known, item: Option<u32>) -> Function {
    let Some(item) = item else {
        let (keys, name, holder) = (Vec::new(), String::new(), String::new());
        return Function {
            keys,
            name,
            method: false,
            plain: false,
            gives_up_self: false,
            holder,
        };
    };
    Function {
        keys: context::keys(view, known, item),
        name: context::name_of(view, item).to_string(),
        method: context::serving_method(view, known, item),
        plain: !context::set_up(view, known, item) && !context::borrows_self(view, item),
        gives_up_self: context::gives_up_self(view, item),
        holder: context::holder_of(view, item).to_string(),
    }
}

fn serves_a_loop(view: &View, binding: u32) -> bool {
    let bindings = view.bindings();
    site::uses(view, &bindings, binding)
        .into_iter()
        .any(|used| context::repeated(view, used).is_some() || site::lent_to_a_loop(view, used))
}

fn site(view: &View, functions: &mut Functions, creation: &Creation) -> Site {
    let (line, column) = view.place(&view.file.text, view.nodes[creation.node as usize].start);
    let looped = creation.binding.is_some_and(|binding| serves_a_loop(view, binding));
    Site {
        line,
        column,
        path: creation.path.clone(),
        shortcut: creation.shortcut,
        fate: creation.fate,
        repeat: context::repeated(view, creation.node),
        within: functions.around(view, creation.node),
        built_once_for_its_loop: looped,
        in_a_route: context::given_to_a_route(view, creation.node),
    }
}

fn read(view: &View, found: &mut PerFile) {
    let bindings = view.bindings();
    let mut functions = Functions {
        known: Known::of(view),
        seen: HashMap::new(),
    };
    found.commands = functions.known.commands.clone();
    for node in view.all() {
        if view.kind(node) == "function_item" {
            if !in_test(view, node) {
                found.functions.push(functions.around(view, node));
            }
            if context::actix_handler(view, node) {
                found.handlers.extend(context::keys(view, &functions.known, node));
            }
            continue;
        }
        if view.kind(node) != "call_expression" || in_test(view, node) {
            continue;
        }
        found.handlers.extend(context::registered(view, &functions.known, node));
        if let Some(name) = callers::method_name(view, node) {
            let from = functions.around(view, node);
            found.methods.push(MethodCall {
                name,
                repeats: context::repeated(view, node).is_some(),
                from,
            });
        }
        if let Some(creation) =
            site::creation(view, &bindings, node).filter(|_| !once(view, node) && !idle::made_on_a_miss(view, node))
        {
            found.sites.push(site(view, &mut functions, &creation));
        }
        if let Some(target) = functions
            .known
            .namesakes
            .called(view, node)
            .or_else(|| methods::called(view, node))
        {
            let (fate, binding) = site::fate(view, &bindings, node);
            let used = fate == Fate::Used && !binding.is_some_and(|binding| serves_a_loop(view, binding));
            let from = functions.around(view, node);
            found.calls.push(Call {
                target,
                repeat: context::repeated(view, node),
                from,
                used,
                followed: false,
            });
        }
    }
}

fn kept_apart(path: &str) -> &'static str {
    if path.starts_with("ureq::") {
        "a `ureq::Agent`"
    } else {
        "a `reqwest::Client`"
    }
}

fn message(site: &Site, reason: &str) -> String {
    let build = if site.shortcut {
        kept_apart(&site.path)
    } else {
        "the client"
    };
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

fn follow_methods(files: &mut BTreeMap<String, PerFile>) {
    let known: Vec<_> = files.values().map(|file| file.facts.clone()).collect();
    let index = methods::Index::of(known.iter());
    for file in files.values_mut() {
        file.calls.retain_mut(|call| {
            let runs = index.resolve(&call.target);
            let certain = runs.is_some();
            call.followed = runs.as_ref() != Some(&call.target);
            call.target = runs.unwrap_or_default();
            certain
        });
    }
}

impl FileRule for HttpClientPerCall {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        if skipped_file(file) || test_tooling(file) {
            return;
        }
        let view = View::of(file);
        let mut found = PerFile {
            facts: methods::Facts::of(file),
            ..PerFile::default()
        };
        read(&view, &mut found);
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), found);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let mut files = self
            .0
            .lock()
            .map(|mut files| std::mem::take(&mut *files))
            .unwrap_or_default();
        follow_methods(&mut files);
        let functions: HashSet<(&String, &String)> = files
            .iter()
            .flat_map(|(path, file)| {
                file.functions
                    .iter()
                    .flat_map(move |one| one.keys.iter().map(move |key| (key, path)))
            })
            .collect();
        let twice = declared_twice(functions.iter().map(|(key, _)| *key));
        let mut calls: HashMap<&String, Vec<&Call>> = HashMap::new();
        for call in files
            .values()
            .flat_map(|file| &file.calls)
            .filter(|call| !twice.contains(&call.target))
        {
            calls.entry(&call.target).or_default().push(call);
        }
        let mut methods: HashMap<&str, Vec<&MethodCall>> = HashMap::new();
        for call in files.values().flat_map(|file| &file.methods) {
            methods.entry(&call.name).or_default().push(call);
        }
        let defined = files.values().flat_map(|file| &file.functions).map(|one| &one.name);
        let project = Project {
            handlers: files.values().flat_map(|file| &file.handlers).collect(),
            calls,
            methods,
            shared_names: declared_twice(defined),
            commands: files.values().flat_map(|file| &file.commands).collect(),
        };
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
