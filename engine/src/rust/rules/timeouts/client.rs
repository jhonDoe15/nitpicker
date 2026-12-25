use super::flow::Flow;
use super::limits::{Limits, named, wrapped};
use super::site::{Kind, Sites, built, in_a_browser, in_test_code, mentions, message};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, callee, calls, in_test, outer_function, report};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

pub const ID: &str = "no-http-client-without-timeout";

const SENDS: &[&str] = &[
    "send",
    "execute",
    "call",
    "run",
    "send_json",
    "send_form",
    "send_string",
    "send_bytes",
    "send_empty",
    "send_multipart",
];
const CONNECTS: &[&str] = &["connect", "connect_lazy"];

struct Waiting {
    finding: Finding,
    function: Option<String>,
}

#[derive(Default)]
struct PerFile {
    waiting: Vec<Waiting>,
    wrapped: Vec<String>,
    functions: Vec<(String, Vec<String>)>,
}

#[derive(Default)]
pub struct ClientWithoutTimeout(Mutex<BTreeMap<String, PerFile>>);

fn limits_time(view: &View) -> bool {
    view.all().any(|node| match view.kind(node) {
        "macro_invocation" => {
            let name = view.field(node, "macro").map_or("", |name| view.text(name));
            name.ends_with("select") && view.text(node).contains("sleep")
        }
        "call_expression" => callee(view, node).is_some_and(named),
        _ => false,
    })
}

fn unlimited(view: &View, limits: &Limits, kind: Kind, call: u32) -> bool {
    let Some(scope) = outer_function(view, call) else {
        return matches!(kind, Kind::Client | Kind::Builder) && built_here(view, kind, call) && !limits.somewhere(call);
    };
    let flow = Flow::of(view, limits.bindings, scope, call);
    if limits.around(&flow) {
        return false;
    }
    match kind {
        Kind::Get => true,
        Kind::Request => flow.called_on(SENDS).is_some(),
        Kind::Endpoint => flow.called_on(CONNECTS).is_some() && !limits.kept_alive(&flow) && !limits.somewhere(call),
        Kind::Client | Kind::Builder => {
            let made = match kind {
                Kind::Builder if built(view, call) => Some(call),
                Kind::Builder => flow.called_on(&["build"]).filter(|_| !flow.passed_on()),
                _ => Some(call),
            };
            let sent = flow.called_on(SENDS).is_some();
            let kept = made.is_some_and(|made| !only_tried(view, made));
            kept && if sent { !limits.beside(&flow) } else { !limits.somewhere(call) }
        }
    }
}

fn only_tried(view: &View, call: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at) {
        let tested = match view.kind(outer) {
            "field_expression" => {
                matches!(view.field(outer, "field").map(|name| view.text(name)), Some("is_ok" | "is_err"))
            }
            "call_expression" => callee(view, outer) == Some("map") && view.text(outer).ends_with("(|_| ())"),
            _ => return false,
        };
        if tested {
            return true;
        }
        at = outer;
    }
    false
}

fn built_here(view: &View, kind: Kind, call: u32) -> bool {
    kind == Kind::Client || built(view, call)
}

fn functions(view: &View) -> Vec<(String, Vec<String>)> {
    let items = view.all().filter(|node| view.kind(*node) == "function_item" && !in_test(view, *node));
    items
        .filter_map(|item| {
            let called = calls(view, item).into_iter().filter_map(|call| callee(view, call)).map(str::to_string);
            Some((view.text(view.field(item, "name")?).to_string(), called.collect()))
        })
        .collect()
}

fn limited<'p>(files: &'p BTreeMap<String, PerFile>) -> HashSet<&'p str> {
    let mut declared: HashMap<&str, Vec<&Vec<String>>> = HashMap::new();
    for (name, called) in files.values().flat_map(|file| &file.functions) {
        declared.entry(name).or_default().push(called);
    }
    let mut found = HashSet::new();
    let mut next: Vec<&'p str> = files.values().flat_map(|file| &file.wrapped).map(String::as_str).collect();
    while let Some(name) = next.pop() {
        let Some([called]) = declared.get(name).map(Vec::as_slice) else { continue };
        if found.insert(name) {
            next.extend(called.iter().map(String::as_str));
        }
    }
    found
}

fn waiting(view: &View, call: u32, message: String) -> impl Iterator<Item = Waiting> {
    let mut own = Vec::new();
    report(view, call, ID, message, &mut own);
    let name = outer_function(view, call).and_then(|item| view.field(item, "name"));
    let function = name.map(|name| view.text(name).to_string());
    own.into_iter().map(move |finding| Waiting { finding, function: function.clone() })
}

fn check(view: &View, out: &mut Vec<Finding>) -> Vec<Waiting> {
    let sites = Sites::of(view);
    let calls = view.all().filter(|node| view.kind(*node) == "call_expression");
    let found = calls.filter_map(|call| Some((call, sites.site(call)?))).filter(|(call, _)| !in_test_code(view, *call));
    let mut found: Vec<(u32, (Kind, String))> = found.collect();
    if found.is_empty() {
        return Vec::new();
    }
    if !limits_time(view) {
        found.retain(|(call, (kind, path))| {
            let whole = matches!(kind, Kind::Client | Kind::Builder) && built_here(view, *kind, *call);
            if whole {
                report(view, *call, ID, message(*kind, path), out);
            }
            !whole
        });
    }
    if found.is_empty() {
        return Vec::new();
    }
    let bindings = view.bindings();
    let limits = Limits::of(view, &bindings, &sites);
    found.retain(|(call, (kind, _))| !in_a_browser(view, *call) && unlimited(view, &limits, *kind, *call));
    found.into_iter().flat_map(|(call, (kind, path))| waiting(view, call, message(kind, &path))).collect()
}

impl crate::engine::FileRule for ClientWithoutTimeout {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let mut found = PerFile::default();
        if ["timeout", "deadline", "select"].iter().any(|word| file.text.contains(word)) {
            found.wrapped = wrapped(&view);
        }
        if mentions(&file.text) {
            found.waiting = check(&view, out);
        }
        found.functions = functions(&view);
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), found);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let mut files = self.0.lock().map(|mut files| std::mem::take(&mut *files)).unwrap_or_default();
        let kept: Vec<Waiting> = files.values_mut().flat_map(|file| std::mem::take(&mut file.waiting)).collect();
        let limited = limited(&files);
        let free = |one: &Waiting| one.function.as_ref().is_none_or(|name| !limited.contains(name.as_str()));
        out.extend(kept.into_iter().filter(free).map(|one| one.finding));
    }
}
