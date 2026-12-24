use super::envelope::names_an_error;
use crate::rust::rules::crates::{model_of, resolved_type};
use crate::rust::rules::support::{View, arguments, callee};

const READS: &[&str] = &["get", "pointer"];

pub fn read_without_error(view: &View, target: u32, call: u32) -> bool {
    if resolved_type(view, &model_of(view.file), target).as_deref() != Some("serde_json::Value") {
        return false;
    }
    let Some(held) = declaration_around(view, call) else { return false };
    let bindings = view.bindings();
    let Some(binding) = view.field(held, "pattern").and_then(|pattern| {
        view.below(pattern).find_map(|node| bindings.declared(node)).filter(|bound| {
            view.text(pattern).trim_start_matches("mut ") == bound.name
        })
    }) else {
        return false;
    };
    let keys: Vec<Option<&str>> = view
        .all()
        .filter(|node| *node != binding.node && bindings.resolve(*node).is_some_and(|read| read.node == binding.node))
        .map(|node| key(view, node))
        .collect();
    !keys.is_empty() && keys.iter().all(|key| key.is_some_and(|key| !key.split('/').any(names_an_error)))
}

fn declaration_around(view: &View, call: u32) -> Option<u32> {
    let mut at = call;
    loop {
        at = view.parent(at)?;
        match view.kind(at) {
            "let_declaration" => return Some(at),
            "await_expression" | "try_expression" | "field_expression" | "call_expression" => {}
            _ => return None,
        }
    }
}

fn key<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    let outer = view.parent(node)?;
    let literal = match view.kind(outer) {
        "index_expression" if view.children(outer).first() == Some(&node) => *view.children(outer).get(1)?,
        "field_expression" => {
            let call = view.parent(outer).filter(|call| view.field(*call, "function") == Some(outer))?;
            callee(view, call).filter(|name| READS.contains(name))?;
            *arguments(view, call).first()?
        }
        _ => return None,
    };
    (view.kind(literal) == "string_literal").then(|| view.text(literal).trim_matches('"'))
}
