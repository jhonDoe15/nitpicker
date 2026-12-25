use super::super::held;
use super::super::takes::Take;
use super::enclosing;
use crate::rust::bindings::{Binding, Bindings};
use crate::rust::rules::per_item::graph;
use crate::rust::rules::support::{View, arguments, callee, in_test, receiver};
use std::ops::Range;

const COPIES: &[&str] = &[
    "self.clone()",
    "Arc::clone(self)",
    "Arc::clone(&self)",
    "self.to_owned()",
];

pub struct Site {
    pub caller: String,
    pub target: String,
    pub at: usize,
    pub apart: bool,
}

pub struct Guard {
    pub method: String,
    pub take: Take,
    pub live: Range<usize>,
}

pub fn of(view: &View, bindings: &Bindings, function: u32, id: &str) -> Vec<Site> {
    let calls = view
        .below(function)
        .filter(|node| view.kind(*node) == "call_expression");
    let site = |call: u32| {
        let copied = on_a_copy(view, bindings, call);
        let target = if copied {
            format!("{}::{}", id.rsplit_once("::")?.0, callee(view, call)?)
        } else if on_self(view, call) {
            graph::called(view, call)?
        } else {
            return None;
        };
        let apart = copied || spawned(view, call, function);
        Some(Site {
            caller: id.to_string(),
            target,
            at: view.nodes[call as usize].start,
            apart,
        })
    };
    calls.filter_map(site).collect()
}

fn on_self(view: &View, call: u32) -> bool {
    let receiver = receiver(view, call).map(|on| view.text(on));
    let passed = || {
        arguments(view, call)
            .first()
            .is_some_and(|first| view.text(*first) == "self")
    };
    let named = || {
        view.field(call, "function")
            .is_some_and(|name| view.text(name).starts_with("Self::"))
    };
    receiver == Some("self") || receiver.is_none() && named() && passed()
}

fn on_a_copy(view: &View, bindings: &Bindings, call: u32) -> bool {
    let holder = receiver(view, call)
        .and_then(|on| bindings.resolve(on))
        .map(|binding| binding.holder);
    let value = holder
        .filter(|holder| view.kind(*holder) == "let_declaration")
        .and_then(|at| view.field(at, "value"));
    value.is_some_and(|value| COPIES.contains(&view.text(value)))
}

fn spawned(view: &View, call: u32, function: u32) -> bool {
    let mut at = view.parent(call);
    while let Some(outer) = at.filter(|outer| *outer != function) {
        let starts =
            view.kind(outer) == "call_expression" && callee(view, outer).is_some_and(|name| name.contains("spawn"));
        if starts {
            return true;
        }
        at = view.parent(outer);
    }
    false
}

pub fn guards(view: &View, bindings: &Bindings) -> Vec<Guard> {
    let calls = view.all().filter(|node| view.kind(*node) == "call_expression");
    let asked = calls.filter_map(|call| {
        Take::of(view, call)
            .zip(asked_for(view, call))
            .map(|found| (call, found))
    });
    let kept = bindings
        .all()
        .iter()
        .filter_map(|binding| Some((binding.holder, kept(view, bindings, binding)?)));
    asked
        .chain(kept)
        .filter_map(|(node, (take, live))| guard(view, node, take, live))
        .collect()
}

fn guard(view: &View, node: u32, take: Take, live: Range<usize>) -> Option<Guard> {
    let method = enclosing(view, node).filter(|_| !in_test(view, node))?;
    Some(Guard {
        method: graph::declared(view, method)?,
        take,
        live,
    })
}

fn asked_for(view: &View, call: u32) -> Option<Range<usize>> {
    let mut at = call;
    loop {
        let outer = view.parent(at)?;
        let valued = view.field(outer, "value") == Some(at);
        let whole = match view.kind(outer) {
            "match_expression" if valued => outer,
            "let_condition" if valued => conditional(view, outer)?,
            "block" | "closure_expression" | "let_declaration" | "function_item" => return None,
            _ => {
                at = outer;
                continue;
            }
        };
        let span = &view.nodes[whole as usize];
        return Some(span.start..span.end);
    }
}

fn conditional(view: &View, condition: u32) -> Option<u32> {
    let mut at = view.parent(condition);
    while let Some(outer) = at {
        match view.kind(outer) {
            "if_expression" | "while_expression" => return Some(outer),
            "block" | "function_item" => return None,
            _ => at = view.parent(outer),
        }
    }
    None
}

fn kept(view: &View, bindings: &Bindings, binding: &Binding) -> Option<(Take, Range<usize>)> {
    let value = view
        .field(binding.holder, "value")
        .filter(|_| view.kind(binding.holder) == "let_declaration")?;
    let live = held::live(view, bindings, binding, bindings.body(binding.holder)?.node);
    let matched = view
        .field(value, "value")
        .filter(|_| view.kind(value) == "match_expression");
    if let Some(take) = matched.and_then(|asked| Take::of(view, asked)) {
        return Some((take, live));
    }
    let named = binding.name.len() > 1 && binding.name.starts_with('_');
    let take = Take::named(view, value).filter(|_| named && !held::is_guard(view, binding))?;
    Some((take, live))
}
