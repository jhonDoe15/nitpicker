use super::cancel::{Loss, handed, keeps_all, lent, loss, outlives, target};
use super::{in_tokio, uses_tokio};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::Bindings;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::per_item::graph::{Site, declared, declared_twice};
use crate::rust::rules::per_item::io::finding;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, callee, in_test, receiver};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

const ID: &str = "no-cancel-unsafe-select-in-loop";

const QUITS: &[&str] = &["panic", "bail", "unreachable", "todo"];

#[derive(Clone)]
struct Cause {
    loss: Loss,
    method: String,
    place: String,
}

type Slot = (String, usize);

struct Raced {
    itself: Option<Cause>,
    target: Option<String>,
    outliving: Vec<usize>,
}

#[derive(Default)]
struct Facts {
    declared: Vec<String>,
    unsafe_in: Vec<(Slot, Option<String>, Cause)>,
    awaits: Vec<(Slot, Slot)>,
    raced: Vec<(Raced, Site)>,
}

#[derive(Default)]
pub struct CancelUnsafeSelect(Mutex<BTreeMap<String, Facts>>);

fn cause(view: &View, call: u32) -> Option<Cause> {
    let file = Path::new(&view.file.path)
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let method = callee(view, call)?.to_string();
    let line = Site::of(view, call).line;
    Some(Cause {
        loss: loss(view, call)?,
        method,
        place: format!("{file}:{line}"),
    })
}

fn leaves(view: &View, value: u32) -> bool {
    let inner = view.children(value);
    match view.kind(value) {
        "return_expression" | "break_expression" => true,
        "expression_statement" | "parenthesized_expression" => inner.first().is_some_and(|inner| leaves(view, *inner)),
        "block" => inner.iter().any(|inner| leaves(view, *inner)),
        "if_expression" => {
            let other = view
                .field(value, "alternative")
                .and_then(|other| view.children(other).last().copied());
            let both = [view.field(value, "consequence"), other];
            both.iter()
                .all(|branch| branch.is_some_and(|branch| leaves(view, branch)))
        }
        "match_expression" => {
            let arms = view
                .field(value, "body")
                .map(|body| view.children(body))
                .unwrap_or_default();
            arms.iter()
                .all(|arm| view.field(*arm, "value").is_some_and(|value| leaves(view, value)))
        }
        "call_expression" => callee(view, value) == Some("exit"),
        "try_expression" => inner.first().is_some_and(|inner| view.text(*inner).starts_with("Err(")),
        "macro_invocation" => {
            let name = view
                .field(value, "macro")
                .and_then(|name| view.text(name).rsplit("::").next());
            name.is_some_and(|name| QUITS.contains(&name))
        }
        _ => false,
    }
}

fn hands_out(view: &View, select: u32, value: u32) -> bool {
    let used = view
        .parent(select)
        .is_some_and(|outer| !matches!(view.kind(outer), "expression_statement" | "block"));
    let kind = view.kind(value);
    let constant = matches!(
        kind,
        "identifier" | "scoped_identifier" | "boolean_literal" | "integer_literal"
    );
    used && (constant || view.text(value).starts_with("Err("))
}

fn goes_on(view: &View, select: u32, branch: u32) -> bool {
    let list = view.parent(branch).map(|list| view.children(list)).unwrap_or_default();
    let others = list
        .iter()
        .copied()
        .filter(|other| *other != branch && view.kind(*other) == "select_branch");
    let mut values = others.filter_map(|other| view.field(other, "value"));
    values.any(|value| !leaves(view, value) && !hands_out(view, select, value))
}

fn around(view: &View, branch: u32) -> Option<u32> {
    let mut at = view.parent(branch)?;
    while view.kind(at) != "macro_invocation" {
        at = view.parent(at)?;
    }
    Some(at)
}

fn helpers(view: &View, bindings: &Bindings, facts: &mut Facts) {
    let awaited = |call: u32| {
        view.parent(call)
            .is_some_and(|outer| view.kind(outer) == "await_expression")
    };
    for call in view
        .all()
        .filter(|node| view.kind(*node) == "call_expression" && awaited(*node))
    {
        let Some(body) = bindings.body(call).filter(|body| body.is_async_function) else {
            continue;
        };
        let Some(name) = declared(view, body.node) else {
            continue;
        };
        let target = target(view, bindings, call);
        if let Some(cause) = cause(view, call) {
            let kept = keeps_all(view, call, |into| lent(view, body.node, into).is_some());
            let on = receiver(view, call)
                .and_then(|on| lent(view, body.node, on))
                .filter(|_| !kept);
            facts
                .unsafe_in
                .extend(on.map(|slot| ((name.clone(), slot), target.clone(), cause)));
        }
        let Some(target) = target else { continue };
        for (slot, node) in handed(view, call).into_iter().enumerate() {
            let from = lent(view, body.node, node).map(|from| (name.clone(), from));
            facts.awaits.extend(from.map(|from| (from, (target.clone(), slot))));
        }
    }
}

fn races(view: &View, bindings: &Bindings, facts: &mut Facts) {
    for branch in view.all().filter(|node| view.kind(*node) == "select_branch") {
        let Some((select, future)) = around(view, branch).zip(view.field(branch, "future")) else {
            continue;
        };
        let Some(turns) = bindings.in_loop(select) else {
            continue;
        };
        let tokio = resolved(view, select).is_some_and(|path| in_tokio(&path) == Some("tokio::select"));
        if !tokio || in_test(view, select) || !goes_on(view, select, branch) {
            continue;
        }
        for call in view.below(future).filter(|node| view.kind(*node) == "call_expression") {
            let outlives = |node: u32| outlives(view, bindings, turns.node, node);
            let on = receiver(view, call).is_some_and(outlives) && !keeps_all(view, call, outlives);
            let outliving = handed(view, call)
                .into_iter()
                .enumerate()
                .filter(|(_, node)| outlives(*node));
            let raced = Raced {
                itself: cause(view, call).filter(|_| on),
                target: target(view, bindings, call),
                outliving: outliving.map(|(slot, _)| slot).collect(),
            };
            if raced.itself.is_some() || raced.target.is_some() && !raced.outliving.is_empty() {
                facts.raced.push((raced, Site::of(view, call)));
            }
        }
    }
}

fn unsafe_slots(files: &BTreeMap<String, Facts>, own: &HashSet<&str>) -> HashMap<Slot, Cause> {
    let twice = declared_twice(files.values().flat_map(|facts| &facts.declared));
    let mut found: HashMap<&Slot, &Cause> = HashMap::new();
    for (slot, target, cause) in files.values().flat_map(|facts| &facts.unsafe_in) {
        if !target.as_deref().is_some_and(|target| own.contains(target)) {
            found.entry(slot).or_insert(cause);
        }
    }
    let mut callers: HashMap<&Slot, Vec<&Slot>> = HashMap::new();
    for (caller, called) in files.values().flat_map(|facts| &facts.awaits) {
        callers.entry(called).or_default().push(caller);
    }
    let mut waiting: Vec<&Slot> = found.keys().copied().collect();
    waiting.sort_unstable();
    while let Some(called) = waiting.pop() {
        let Some(cause) = found.get(called).copied().filter(|_| !twice.contains(&called.0)) else {
            continue;
        };
        for caller in callers.remove(called).unwrap_or_default() {
            if !found.contains_key(caller) {
                found.insert(caller, cause);
                waiting.push(caller);
            }
        }
    }
    let known = found.into_iter().filter(|(slot, _)| !twice.contains(&slot.0));
    known.map(|(slot, cause)| (slot.clone(), cause.clone())).collect()
}

fn message(site: &Site, cause: &Cause, helper: bool) -> String {
    let what = if helper {
        format!(
            "`{}` awaits `{}` ({}), which is not cancellation safe",
            site.text, cause.method, cause.place
        )
    } else {
        format!("`{}` is not cancellation safe", site.text)
    };
    let (lost, fix) = match cause.loss {
        Loss::Read => (
            "the bytes it already read are lost and the next turn of the loop reads from the middle",
            "read",
        ),
        Loss::Written => ("only a part of the data is written and the loop goes on", "write"),
    };
    format!(
        "{what}: when another branch of this `select!` finishes first, {lost}. Keep one future for all turns (pinned \
         before the loop, polled as `&mut future`), or {fix} in a task of its own."
    )
}

impl FileRule for CancelUnsafeSelect {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _: &mut Vec<Finding>) {
        if !file.text.contains("async") || skipped_file(file) || !uses_tokio(file) {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        let mut facts = Facts::default();
        let functions = view
            .all()
            .filter(|node| view.kind(*node) == "function_item" && !in_test(&view, *node));
        facts.declared = functions.filter_map(|function| declared(&view, function)).collect();
        helpers(&view, &bindings, &mut facts);
        races(&view, &bindings, &mut facts);
        if let Ok(mut files) = self.0.lock() {
            files.insert(file.path.clone(), facts);
        }
    }

    fn finish(&self, _: &crate::engine::Project, out: &mut Vec<Finding>) {
        let files = self
            .0
            .lock()
            .map(|mut files| std::mem::take(&mut *files))
            .unwrap_or_default();
        let own: HashSet<&str> = files
            .values()
            .flat_map(|facts| &facts.declared)
            .map(String::as_str)
            .collect();
        let slots = unsafe_slots(&files, &own);
        for (file, facts) in &files {
            for (raced, site) in &facts.raced {
                let target = raced.target.as_ref();
                let known = target.is_some_and(|target| own.contains(target.as_str()));
                let itself = raced.itself.as_ref().filter(|_| !known);
                let behind = target.and_then(|target| {
                    raced
                        .outliving
                        .iter()
                        .find_map(|slot| slots.get(&(target.clone(), *slot)))
                });
                let Some(cause) = itself.or(behind) else { continue };
                let found = finding(file, site, message(site, cause, itself.is_none()));
                out.push(Finding {
                    rule: ID.to_string(),
                    ..found
                });
            }
        }
    }
}
