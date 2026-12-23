//! What one call starts itself, and which project functions it runs.
use super::Start;
use super::held::{Fate, fate, is_dropped, is_stepped, stepped_from};
use super::listeners::{Listeners, emitted};
use super::runners::{function_of, is_async, started};
use crate::typescript::rules::effects::callees::declarations::{
    callee_declaration, declaration_package, function_like, unwrapped,
};
use crate::typescript::rules::effects::callees::implementations::{Index, implementations_of};
use crate::typescript::rules::effects::flow::is_sync_callee;
use crate::typescript::rules::effects::views::{At, call_view};
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::tables::{kind as k, type_flags};
use std::rc::Rc;

const MOST_PARTS: usize = 64;

/// The project's indexes, built when a call first needs them.
pub trait Indexes {
    fn implementations(&mut self, types: &mut Types) -> Rc<Index>;
    fn listeners(&mut self, types: &mut Types) -> Rc<Listeners>;
}

/// A call into project functions: their handles, one of which runs.
pub struct Edge {
    pub label: String,
    pub targets: Vec<At>,
}

#[derive(Default)]
pub struct Effect {
    pub direct: Vec<Start>,
    pub edges: Vec<Edge>,
}

fn targets(types: &mut Types, indexes: &mut dyn Indexes, call: &At) -> Vec<At> {
    let Some(callee) = call.child("expression").map(|callee| unwrapped(&callee)) else {
        return Vec::new();
    };
    if matches!(callee.kind(), k::ARROW_FUNCTION | k::FUNCTION_EXPRESSION) {
        return Vec::new();
    }
    let name = if callee.is(k::PROPERTY_ACCESS_EXPRESSION) {
        callee.child("name")
    } else {
        Some(callee)
    };
    let Some(declaration) = name.and_then(|name| callee_declaration(types, &name)) else {
        return Vec::new();
    };
    if is_declaration_file(&declaration.path) || declaration_package(types, &declaration).is_some() {
        return Vec::new();
    }
    if call.is(k::NEW_EXPRESSION) {
        let members = if declaration.is(k::CLASS_DECLARATION) {
            declaration.listed("members")
        } else {
            Vec::new()
        };
        return members
            .into_iter()
            .filter(|member| member.is(k::CONSTRUCTOR) && member.child("body").is_some())
            .collect();
    }
    match function_like(&declaration) {
        Some(function) => vec![function],
        None => {
            let index = indexes.implementations(types);
            implementations_of(types, &index, &declaration)
        }
    }
}

fn label(types: &mut Types, call: &At) -> String {
    let view = if call.is(k::CALL_EXPRESSION) {
        call_view(types, call)
    } else {
        None
    };
    view.map(|view| view.label).unwrap_or_else(|| {
        let callee = call
            .child("expression")
            .map(|callee| callee.table.node_text(callee.index).to_string());
        format!("new {}()", callee.unwrap_or_default())
    })
}

/// Whether the value is a `Promise`, which runs whether or not anyone calls `then`.
fn is_promise(types: &mut Types, node: &At) -> bool {
    let Some(kind) = types.type_at_handle(&node.handle()) else {
        return false;
    };
    let mut pending = vec![kind];
    let mut left = MOST_PARTS;
    while let Some(part) = pending.pop() {
        if left == 0 {
            break;
        }
        left -= 1;
        if part.flags & (type_flags::UNION | type_flags::INTERSECTION) != 0 {
            pending.extend(types.parts(&part).iter().cloned());
        } else if part.flags & type_flags::TYPE_PARAMETER != 0 {
            pending.extend(types.base_constraint(&part));
        } else if let Some(symbol) = types.symbol(&part).filter(|symbol| symbol.name == "Promise")
            && symbol.declarations.iter().any(|each| each.contains(".d.ts"))
        {
            return true;
        }
    }
    false
}

fn is_settled_value(call: &At) -> bool {
    let Some(access) = call
        .child("expression")
        .filter(|access| access.is(k::PROPERTY_ACCESS_EXPRESSION))
    else {
        return false;
    };
    let owner = access.child("expression").and_then(|owner| owner.identifier());
    let method = access.child("name").and_then(|name| name.text());
    owner.as_deref() == Some("Promise") && matches!(method.as_deref(), Some("resolve" | "reject"))
}

/// The start of a promise that nothing holds, or that only a property keeps.
fn promised(types: &mut Types, indexes: &mut dyn Indexes, call: &At) -> Option<Start> {
    if is_stepped(call) || is_settled_value(call) {
        return None;
    }
    let held = fate(call);
    if matches!(held, Fate::Handed) || !is_promise(types, call) {
        return None;
    }
    let waited = matches!(held, Fate::Kept);
    if !waited && !is_dropped(types, call) {
        return None;
    }
    let mut base = call.clone();
    while let Some(from) = stepped_from(&base)
        .map(|from| unwrapped(&from))
        .filter(|from| from.is(k::CALL_EXPRESSION))
    {
        base = from;
    }
    if base.index != call.index && is_settled_value(&base) && stepped_from(call).is_none() {
        return None;
    }
    let task = match targets(types, indexes, &base).as_slice() {
        [only] => only.handle(),
        _ => String::new(),
    };
    Some(Start {
        via: "promise",
        waited,
        task,
        site: call.handle(),
        path: vec![label(types, &base)],
    })
}

/// The functions passed by name to a callee that runs them before it returns.
fn run_by_reference(types: &mut Types, call: &At) -> Vec<At> {
    let callee = call.child("expression").and_then(|callee| callee.child("name")?.text());
    if !callee.is_some_and(|name| is_sync_callee(&name) && name != "catch") {
        return Vec::new();
    }
    let references = call.listed("arguments").into_iter();
    let references = references.filter(|value| matches!(value.kind(), k::IDENTIFIER | k::PROPERTY_ACCESS_EXPRESSION));
    references.filter_map(|value| function_of(types, &value)).collect()
}

pub fn effect(types: &mut Types, indexes: &mut dyn Indexes, call: &At) -> Effect {
    let mut effect = Effect::default();
    effect.direct.extend(promised(types, indexes, call));
    if let Some(started) = started(types, call) {
        let path = vec![label(types, call)];
        let task = started.task.map(|task| task.handle()).unwrap_or_default();
        effect.direct.push(Start {
            via: started.via,
            waited: started.waited,
            task,
            site: call.handle(),
            path,
        });
    } else {
        for function in run_by_reference(types, call) {
            effect.edges.push(Edge {
                label: label(types, call),
                targets: vec![function],
            });
        }
    }
    for listener in emitted(types, &mut |types| indexes.listeners(types), call) {
        let path = vec![label(types, call)];
        if is_async(types, &listener) {
            let (task, site) = (listener.handle(), call.handle());
            effect.direct.push(Start {
                via: "listener",
                waited: false,
                task,
                site,
                path,
            });
        } else {
            effect.edges.push(Edge {
                label: label(types, call),
                targets: vec![listener],
            });
        }
    }
    let targets = targets(types, indexes, call);
    if !targets.is_empty() {
        effect.edges.push(Edge {
            label: label(types, call),
            targets,
        });
    }
    effect
}
