use crate::rust::rules::per_item::batch::around::record::saves_itself;
use crate::rust::rules::per_item::queries::{connection, library};
use crate::rust::rules::per_item::shape::{chain, few};
use crate::rust::rules::support::{Origin, View, arguments, callee, calls, origin, receiver};

const TEXT: &[&str] = &["split", "split_whitespace", "chars", "bytes"];

fn walked(view: &View, around: u32) -> Option<u32> {
    if view.kind(around) == "for_expression" {
        return view.field(around, "value");
    }
    view.parent(around)
        .and_then(|list| view.parent(list))
        .and_then(|call| receiver(view, call))
}

fn loaded(view: &View, link: u32) -> bool {
    match view.kind(link) {
        "await_expression" => true,
        "call_expression" => {
            library(view, link).is_some() || arguments(view, link).iter().any(|given| connection(view, *given))
        }
        _ => false,
    }
}

fn measured(view: &View, range: u32) -> Option<u32> {
    let counts = |call: &u32| callee(view, *call) == Some("len");
    let counted = (view.kind(range) == "range_expression").then(|| calls(view, range).into_iter().find(counts));
    receiver(view, counted??)
}

fn traced(view: &View, node: u32, steps: usize) -> bool {
    let links = chain(view, node);
    let text = links
        .iter()
        .any(|link| callee(view, *link).is_some_and(|name| TEXT.contains(&name)));
    if text || few(view, node) {
        return false;
    }
    if links.iter().any(|link| loaded(view, *link)) {
        return true;
    }
    if let Some(list) = links.last().and_then(|range| measured(view, *range)) {
        return traced(view, list, steps);
    }
    if links.len() > 1 && links.last().is_some_and(|base| view.kind(*base) == "self") {
        return saves_itself(view, node);
    }
    let Some(&base) = links
        .last()
        .filter(|base| view.kind(**base) == "identifier" && steps > 0)
    else {
        return false;
    };
    match origin(view, base, view.text(base)) {
        Origin::Parameter => true,
        Origin::Value(value) => traced(view, value, steps - 1),
        Origin::Unknown => false,
    }
}

pub fn walks_data(view: &View, around: u32) -> bool {
    walked(view, around).is_some_and(|list| traced(view, list, 6))
}
