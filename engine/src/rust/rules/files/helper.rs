use super::loops::{around, persists, placed_on_purpose, waits};
use super::ops;
use super::value::{Context, Key};
use crate::rust::rules::per_item::graph::{declared, in_file};
use crate::rust::rules::support::{View, in_test};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Does {
    Once,
    InLoop,
    Format,
}

#[derive(Clone, Copy)]
pub struct Takes {
    pub does: Does,
    pub writes: bool,
}

fn open_type(view: &View, function: u32, parameter: u32) -> bool {
    let Some(written) = view.field(parameter, "type") else {
        return false;
    };
    let text = view.text(written).trim_start_matches(['&', ' ']);
    let text = text.strip_prefix("mut ").unwrap_or(text);
    let header_end = view
        .field(function, "body")
        .map_or(0, |body| view.nodes[body as usize].start);
    let header = view
        .file
        .text
        .get(view.nodes[function as usize].start..header_end)
        .unwrap_or_default();
    let bounded = |text: &str| text.contains("Write") || text.contains("Read");
    if text.starts_with("impl ") || text.starts_with("dyn ") {
        return bounded(text);
    }
    let generic = view.field(function, "type_parameters").is_some_and(|generics| {
        view.below(generics)
            .any(|node| view.kind(node) == "type_identifier" && view.text(node) == text)
    });
    generic && bounded(header)
}

fn takes(context: &Context, function: u32, binding: u32) -> Option<Takes> {
    let view = context.view;
    let body = view.field(function, "body")?;
    let key = Key::Binding(binding);
    if persists(context, body, &key) {
        return None;
    }
    let uses = view.below(body).filter_map(|node| {
        let (on, op) = ops::of(context, node)?;
        context.subject(on).filter(|on| on.key == key)?;
        let writes = op.writes();
        if op.format() {
            return Some(Takes {
                does: Does::Format,
                writes,
            });
        }
        let loops = around(view, node, Some(binding));
        if loops.is_empty() {
            return Some(Takes {
                does: Does::Once,
                writes,
            });
        }
        let meant = waits(context, &loops) || placed_on_purpose(context, &loops, &key);
        (!meant).then_some(Takes {
            does: Does::InLoop,
            writes,
        })
    });
    uses.max_by_key(|takes| takes.does)
}

pub fn of(context: &Context) -> Vec<((String, usize), Takes)> {
    let view = context.view;
    let mut found = Vec::new();
    for function in view.all().filter(|node| view.kind(*node) == "function_item") {
        if in_test(view, function) {
            continue;
        }
        let Some(list) = view.field(function, "parameters") else {
            continue;
        };
        let parameters = view
            .children(list)
            .iter()
            .copied()
            .filter(|one| view.kind(*one) == "parameter");
        for (at, parameter) in parameters.enumerate() {
            let pattern = view
                .field(parameter, "pattern")
                .filter(|_| open_type(view, function, parameter));
            let Some(takes) = pattern.and_then(|pattern| takes(context, function, pattern)) else {
                continue;
            };
            let names = declared(view, function).into_iter().chain(in_file(view, function));
            found.extend(names.map(|name| ((name, at), takes)));
        }
    }
    found
}
