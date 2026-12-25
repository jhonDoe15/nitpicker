use super::callers::{Calls, always_limited};
use super::flow::Flow;
use super::limits::{Limits, Under, may_limit, named};
use super::site::{Kind, Sites, built, in_a_browser, in_test_code, may_run_a_request, mentions, message};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, callee, outer_function, report};
use std::cell::LazyCell;
use std::collections::{BTreeMap, HashSet};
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
    function: Option<u32>,
}

#[derive(Default)]
struct Found {
    waiting: BTreeMap<String, Vec<Waiting>>,
    calls: BTreeMap<String, Calls>,
}

#[derive(Default)]
pub struct ClientWithoutTimeout(Mutex<Found>);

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
    if limits.covered.contains(&call) {
        return false;
    }
    let ends = match kind {
        Kind::Request => SENDS,
        Kind::Endpoint => &["connect_lazy"],
        _ => &[],
    };
    let flow = Flow::of(view, limits.values, (scope, call), ends);
    match kind {
        Kind::Get => true,
        Kind::Request => flow.called_on(SENDS).is_some() && !limits.passed_on(&flow),
        Kind::Endpoint => {
            let connects = flow.called_on(CONNECTS).is_some() && !limits.passed_on(&flow);
            connects && !limits.kept_alive(&flow) && !limits.somewhere(call)
        }
        Kind::Client | Kind::Builder => {
            let made = match kind {
                Kind::Builder if built(view, call) => Some(call),
                Kind::Builder => flow.called_on(&["build"]).filter(|_| !limits.passed_on(&flow)),
                _ => Some(call),
            };
            let sent = flow.called_on(SENDS).is_some();
            let kept = made.is_some_and(|made| !only_tried(view, made));
            kept && if sent {
                !limits.beside(&flow)
            } else {
                !limits.somewhere(call)
            }
        }
    }
}

fn only_tried(view: &View, call: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at) {
        let tested = match view.kind(outer) {
            "field_expression" => {
                matches!(
                    view.field(outer, "field").map(|name| view.text(name)),
                    Some("is_ok" | "is_err")
                )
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

fn waiting(view: &View, call: u32, message: String) -> impl Iterator<Item = Waiting> {
    let mut own = Vec::new();
    report(view, call, ID, message, &mut own);
    let function = outer_function(view, call);
    own.into_iter().map(move |finding| Waiting { finding, function })
}

fn check(view: &View, under: &LazyCell<Under, impl FnOnce() -> Under>, out: &mut Vec<Finding>) -> Vec<Waiting> {
    let sites = Sites::of(view);
    let calls = view.all().filter(|node| view.kind(*node) == "call_expression");
    let found = calls
        .filter_map(|call| Some((call, sites.site(call)?)))
        .filter(|(call, _)| !in_test_code(view, *call));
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
    let limits = Limits::of(view, &sites, under);
    found.retain(|(call, (kind, _))| !in_a_browser(view, *call) && unlimited(view, &limits, *kind, *call));
    found
        .into_iter()
        .flat_map(|(call, (kind, path))| waiting(view, call, message(kind, &path)))
        .collect()
}

impl crate::engine::FileRule for ClientWithoutTimeout {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let under = LazyCell::new(|| Under::of(&view));
        let waiting = if mentions(&file.text) {
            check(&view, &under, out)
        } else {
            Vec::new()
        };
        if waiting.is_empty() && !may_run_a_request(&file.path) {
            return;
        }
        let none = HashSet::new();
        let calls = Calls::of(&view, if may_limit(&view) { &under.covered } else { &none });
        if let Ok(mut found) = self.0.lock() {
            found.waiting.insert(file.path.clone(), waiting);
            found.calls.insert(file.path.clone(), calls);
        }
    }

    fn finish(&self, _project: &crate::engine::Project, out: &mut Vec<Finding>) {
        let Found { waiting, calls } = self
            .0
            .lock()
            .map(|mut found| std::mem::take(&mut *found))
            .unwrap_or_default();
        if waiting.values().all(Vec::is_empty) {
            return;
        }
        let limited = always_limited(&calls);
        for (file, waiting) in &waiting {
            let free = |one: &&Waiting| {
                one.function
                    .is_none_or(|item| !limited.contains(&(file.as_str(), item)))
            };
            out.extend(waiting.iter().filter(free).map(|one| one.finding.clone()));
        }
    }
}
