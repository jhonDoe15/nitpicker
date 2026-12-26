use super::facts::written;
use super::{FIELD, METHOD, OPENED, RESULT, STEP, TYPE};
use crate::rust::bindings::{Binding, Hint, base};
use crate::rust::rules::per_item::graph;
use crate::rust::rules::support::{View, arguments, callee, holder_value, receiver};

const STEPS: usize = 24;
const LETS: &[&str] = &["let_declaration", "let_condition"];
const OPENS: &[&str] = &["Some", "Ok"];
const POINTERS: &[&str] = &["Arc::new", "Rc::new", "Box::new"];

fn first(view: &View, node: u32) -> Option<u32> {
    view.children(node)
        .iter()
        .copied()
        .find(|child| view.kind(*child) != "mutable_specifier")
}

fn after(chain: &str, step: char, name: &str) -> String {
    format!("{chain}{STEP}{step}{name}")
}

fn opened(chain: &str) -> String {
    format!("{chain}{STEP}{OPENED}")
}

fn parameter(view: &View, binding: &Binding) -> Option<String> {
    let written = written(view, view.field(binding.holder, "type")?);
    let pattern = view.field(binding.holder, "pattern")?;
    if view.kind(pattern) != "tuple_struct_pattern" {
        return (view.kind(pattern) == "identifier").then(|| format!("{TYPE}{written}"));
    }
    let named = view
        .field(pattern, "type")
        .is_some_and(|name| base(view.text(name)) == base(&written));
    (named && view.children(pattern).last() == Some(&binding.node)).then(|| opened(&format!("{TYPE}{written}")))
}

fn held(view: &View, binding: &Binding, steps: usize) -> Option<String> {
    if view.kind(binding.holder) == "parameter" {
        return parameter(view, binding);
    }
    if !LETS.contains(&view.kind(binding.holder)) {
        return None;
    }
    let pattern = view.field(binding.holder, "pattern")?;
    let opens = view.kind(pattern) == "tuple_struct_pattern"
        && view
            .field(pattern, "type")
            .is_some_and(|name| OPENS.contains(&view.text(name)));
    if pattern != binding.node && !(opens && view.children(pattern).last() == Some(&binding.node)) {
        return None;
    }
    let from = match view.field(binding.holder, "type") {
        Some(kind) => Some(format!("{TYPE}{}", written(view, kind))),
        None => value(view, holder_value(view, binding.holder)?, steps),
    }?;
    Some(if opens { opened(&from) } else { from })
}

fn own_type(view: &View, node: u32) -> Option<String> {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        if view.kind(outer) == "impl_item" {
            return view
                .field(outer, "type")
                .map(|kind| format!("{TYPE}{}", written(view, kind)));
        }
        at = view.parent(outer);
    }
    None
}

fn made(view: &View, call: u32, steps: usize) -> Option<String> {
    if let Some(on) = receiver(view, call).filter(|on| view.kind(*on) != "self") {
        return Some(after(&value(view, on, steps)?, METHOD, callee(view, call)?));
    }
    let function = view.field(call, "function").map_or("", |function| view.text(function));
    if POINTERS.iter().any(|pointer| {
        let path = function.strip_suffix(pointer);
        path.is_some_and(|path| path.is_empty() || path.ends_with("::"))
    }) {
        return value(view, *arguments(view, call).first()?, steps);
    }
    Some(format!("{RESULT}{}", graph::called(view, call)?))
}

fn value(view: &View, node: u32, steps: usize) -> Option<String> {
    let steps = steps.checked_sub(1)?;
    match view.kind(node) {
        "self" => own_type(view, node),
        "identifier" => {
            let bindings = view.bindings();
            let binding = bindings.resolve(node)?;
            match &binding.hint {
                Hint::Guard => None,
                _ => held(view, binding, steps),
            }
        }
        "field_expression" => {
            let on = value(view, view.field(node, "value")?, steps)?;
            Some(after(&on, FIELD, view.text(view.field(node, "field")?)))
        }
        "call_expression" => made(view, node, steps),
        "struct_expression" => Some(format!("{TYPE}{}", written(view, view.field(node, "name")?))),
        "try_expression" => Some(opened(&value(view, first(view, node)?, steps)?)),
        "reference_expression" => value(view, view.field(node, "value")?, steps),
        "parenthesized_expression" | "await_expression" => value(view, first(view, node)?, steps),
        "unary_expression" if view.text(node).starts_with('*') => value(view, first(view, node)?, steps),
        _ => None,
    }
}

pub fn called(view: &View, call: u32) -> Option<String> {
    let method = receiver(view, call).filter(|on| view.kind(*on) != "self");
    match method {
        Some(on) => Some(after(&value(view, on, STEPS)?, METHOD, callee(view, call)?)),
        None => graph::called(view, call),
    }
}
