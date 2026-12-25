use super::calls::{Called, store_of};
use super::facts::declared::{declaration_of, key_of};
use super::facts::unique::asked;
use super::facts::{Drop, Facts, Key, Use, shown};
use super::harms::Judge;
use super::walk::{Calls, Outcome, Site, Start, Walk};
use crate::rust::rules::failures::in_transaction::is_test_code;
use crate::rust::rules::per_item::queries::behind_locals;
use crate::rust::rules::support::{View, arguments, callee, declaration, outer_function, receiver};
use crate::wording::verbs::Act;
use crate::wording::words;
use std::collections::HashMap;
use std::rc::Rc;

const MOST_STEPS: usize = 400_000;
const MOST_NODES: usize = 50_000;
const WALKS: &[&str] = &["iter", "into_iter", "iter_mut", "drain", "values", "keys", "filter"];
const WORKING: &[&str] = &[
    "process",
    "sync",
    "synchronize",
    "run",
    "handle",
    "apply",
    "refresh",
    "import",
    "perform",
    "execute",
    "attempt",
    "poll",
    "backfill",
    "reconcile",
    "crawl",
    "ingest",
    "deliver",
    "migrate",
    "rebuild",
    "replay",
];
const PASSES_FAILURE: &[&str] = &[
    "map_err",
    "context",
    "with_context",
    "wrap_err",
    "wrap_err_with",
    "change_context",
];

struct Function<'a, 'f> {
    view: &'a View<'f>,
    node: u32,
    calls: Calls<'a, 'f>,
}

fn is_given_to_map(view: &View, closure: u32) -> bool {
    let call = view.parent(closure).and_then(|list| view.parent(list));
    call.is_some_and(|call| {
        let on = receiver(view, call).and_then(|on| callee(view, on));
        callee(view, call) == Some("map") && on.is_some_and(|name| WALKS.contains(&name))
    })
}

fn is_awaited(view: &View, node: u32) -> bool {
    let outer = std::iter::successors(view.parent(node), |at| view.parent(*at));
    let mut outer = outer.take_while(|at| !matches!(view.kind(*at), "block" | "closure_expression" | "function_item"));
    outer.any(|at| view.kind(at) == "await_expression")
}

fn is_a_closure_answer(view: &View, call: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "closure_expression" => {
                let is_run = is_given_to_map(view, outer) || is_awaited(view, outer);
                return is_run && view.field(outer, "body") == Some(at);
            }
            "block" if super::calls::fate::is_tail(view, at) => at = outer,
            _ => return false,
        }
    }
    false
}

fn known_calls(view: &View, function: u32) -> HashMap<u32, Rc<Called>> {
    let mut found = HashMap::new();
    for node in view.below(function) {
        let value = match view.kind(node) {
            "await_expression" => view.children(node).last().copied(),
            "call_expression" => {
                let is_awaited = view
                    .parent(node)
                    .is_some_and(|outer| view.kind(outer) == "await_expression");
                let blocks = || store_of(view, node).is_some_and(super::calls::Store::may_block);
                Some(node).filter(|_| !is_awaited && (is_a_closure_answer(view, node) || blocks()))
            }
            _ => None,
        };
        if let Some(called) = value.and_then(|value| Called::of(view, value)) {
            found.insert(node, Rc::new(called));
        }
    }
    found
}

fn gives_its_answer_here(view: &View, node: u32, called: &Called) -> bool {
    view.kind(node) == "await_expression" || called.is_query()
}

fn unwrapped(view: &View, node: u32) -> Option<u32> {
    let mut at = node;
    loop {
        let outer = view.parent(at)?;
        match view.kind(outer) {
            "try_expression" => return Some(outer),
            "field_expression" => {
                let call = view.parent(outer).filter(|call| receiver(view, *call) == Some(at))?;
                match callee(view, call)? {
                    "unwrap" | "expect" => return Some(call),
                    name if PASSES_FAILURE.contains(&name) => at = call,
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
}

impl Function<'_, '_> {
    fn handed_by(&self, outcome: &Outcome) -> Option<Key> {
        let is_kept = !outcome.hands_on || outcome.is_kept || tells_it_was_not_done(self.view, self.node);
        if is_kept { None } else { key_of(self.view, self.node) }
    }

    fn judge<'j>(&'j self, site: u32, read: &'j Called, outcome: &'j Outcome) -> Judge<'j, 'j> {
        Judge {
            view: self.view,
            calls: &self.calls,
            function: self.node,
            site,
            read,
            outcome,
        }
    }

    fn conditions(&self, read: &Called) -> Vec<String> {
        let view = self.view;
        if !read.is_query() || read.sql.is_some() {
            return read.given.clone();
        }
        let links = behind_locals(view, read.call)
            .into_iter()
            .filter(|link| view.kind(*link) == "call_expression");
        let given: Vec<u32> = links.flat_map(|link| arguments(view, link)).collect();
        let local = |node: u32| {
            let holder = declaration(view, node, view.text(node)).filter(|_| view.kind(node) == "identifier")?;
            view.field(holder, "value")
        };
        let held = given.iter().filter_map(|node| local(*node));
        given
            .iter()
            .copied()
            .chain(held)
            .map(|node| view.text(node).to_string())
            .collect()
    }

    fn drop(&self, node: u32, read: &Called, steps: &mut usize) -> Option<Drop> {
        let (outcome, taken) = Walk::of(
            &self.calls,
            self.node,
            Site {
                node,
                start: Start::Fails,
            },
        )
        .run();
        *steps += taken;
        let at = outcome.dropped_at.filter(|_| !outcome.is_kept)?;
        let wrong = self.judge(node, read, &outcome).wrongs();
        let handed_by = self.handed_by(&outcome);
        (wrong.is_some() || handed_by.is_some()).then(|| Drop {
            at: self.view.place(&self.view.file.text, at),
            shown: shown(read),
            read: (!read.is_query()).then(|| Key::of(self.view, read.call)),
            is_certain: outcome.is_certain,
            asked: asked(&read.name, &self.conditions(read), read.sql.as_deref()),
            wrong,
            handed_by,
        })
    }

    fn used(&self, node: u32, read: &Called, steps: &mut usize) -> Option<Use> {
        let outer = unwrapped(self.view, node);
        let site = outer.unwrap_or(node);
        let (outcome, taken) = Walk::of(
            &self.calls,
            self.node,
            Site {
                node: site,
                start: Start::IsEmpty,
            },
        )
        .run();
        *steps += taken;
        let wrong = (!outcome.is_kept)
            .then(|| self.judge(site, read, &outcome).wrongs())
            .flatten();
        let handed_by = self.handed_by(&outcome);
        (wrong.is_some() || handed_by.is_some()).then(|| Use {
            of: Key::of(self.view, read.call),
            is_unwrapped: outer.is_some(),
            wrong,
            handed_by,
        })
    }
}

fn tells_it_was_not_done(view: &View, function: u32) -> bool {
    let text = |field: &str| view.field(function, field).map_or("", |node| view.text(node));
    let gives: String = text("return_type").split_whitespace().collect();
    let first = words(text("name")).into_iter().next().unwrap_or_default();
    (gives == "bool" || gives.contains("Result<bool")) && WORKING.contains(&first.as_str())
}

fn hands_on(view: &View, function: u32) -> bool {
    let gives: String = view
        .field(function, "return_type")
        .map_or("", |ty| view.text(ty))
        .split_whitespace()
        .collect();
    !gives.is_empty() && !gives.contains("Result<()") && !gives.contains("Response")
}

pub fn facts(view: &View) -> Facts {
    let mut facts = Facts {
        file: view.file.path.clone(),
        ..Facts::default()
    };
    let mut steps = 0;
    for node in view
        .all()
        .filter(|node| matches!(view.kind(*node), "function_item" | "function_signature_item"))
    {
        if is_test_code(view, node) {
            continue;
        }
        facts.declared.extend(declaration_of(view, node));
        if view.field(node, "body").is_none() || steps > MOST_STEPS || view.below(node).count() > MOST_NODES {
            continue;
        }
        let known = known_calls(view, node);
        let is_of_use = known.values().any(|called| called.changes_a_store()) || hands_on(view, node);
        if known.is_empty() || !is_of_use {
            continue;
        }
        let function = Function {
            view,
            node,
            calls: Calls { view, known },
        };
        let mut sites: Vec<(u32, Rc<Called>)> = function.calls.inside(node);
        sites
            .retain(|(site, one)| gives_its_answer_here(view, *site, one) && outer_function(view, *site) == Some(node));
        for (site, called) in sites {
            if steps > MOST_STEPS {
                break;
            }
            if called.reads_a_store(view) {
                facts.drops.extend(function.drop(site, &called, &mut steps));
            }
            let is_change = called.act.is_some_and(Act::is_change);
            if !called.is_query() && !is_change && !called.is_cache() {
                facts.uses.extend(function.used(site, &called, &mut steps));
            }
        }
    }
    facts
}
