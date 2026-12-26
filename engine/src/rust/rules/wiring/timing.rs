//! A type that compares or subtracts readings of the clock is timing something itself, so none of its reads is
//! reported. Moving a reading by a length of time, as an expiry does, is not timing.
use crate::rust::rules::support::{View, arguments, bound, callee, calls, receiver};
use std::collections::HashSet;

const OPERATORS: &[&str] = &["-", "<", ">", "<=", ">=", "==", "!="];
const SINCE: &[&str] = &["duration_since", "signed_duration_since", "checked_duration_since"];
const SPANS: &[&str] = &["Duration::", "TimeDelta::", "Days::", "Months::"];

fn reads_clock(view: &View, node: u32, names: &HashSet<String>) -> bool {
    view.below(node).any(|inner| {
        view.kind(inner) == "identifier" && names.contains(view.text(inner))
            || view.kind(inner) == "call_expression" && matches!(callee(view, inner), Some("now" | "now_utc"))
    })
}

/// The fields and parameters of the file that are declared as a length of time.
fn span_names<'f>(view: &View<'f>) -> HashSet<&'f str> {
    let declared = view
        .all()
        .filter(|node| matches!(view.kind(*node), "field_declaration" | "parameter"));
    declared
        .filter_map(|node| {
            let kind = view.text(view.field(node, "type")?);
            let name = view.field(node, "name").or_else(|| view.field(node, "pattern"))?;
            (kind.ends_with("Duration") || kind.ends_with("TimeDelta")).then(|| view.text(name))
        })
        .collect()
}

fn is_span(view: &View, node: u32, spans: &HashSet<&str>) -> bool {
    let text = view.text(node);
    view.kind(node).ends_with("_literal")
        || spans.contains(text.rsplit('.').next().unwrap_or_default())
        || SPANS.iter().any(|span| text.contains(span))
        || text.rsplit("::").next().is_some_and(|name| {
            name.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
}

fn operator<'f>(view: &View<'f>, node: u32) -> &'f str {
    let (Some(left), Some(right)) = (view.field(node, "left"), view.field(node, "right")) else {
        return "";
    };
    let (from, to) = (view.nodes[left as usize].end, view.nodes[right as usize].start);
    view.file.text.get(from..to).unwrap_or_default().trim()
}

/// Whether the value is a reading of the clock, converted by method calls or not.
fn is_reading(view: &View, value: u32) -> bool {
    let mut at = value;
    loop {
        if view.kind(at) == "try_expression" {
            let Some(inner) = view.children(at).first() else {
                return false;
            };
            at = *inner;
            continue;
        }
        if view.kind(at) != "call_expression" {
            return false;
        }
        if matches!(callee(view, at), Some("now" | "now_utc")) {
            return true;
        }
        let Some(inner) = receiver(view, at) else { return false };
        at = inner;
    }
}

/// A reading kept as a start is timed wherever it goes. An `.elapsed()` on anything counts: the reading it measures
/// from may be kept anywhere.
pub fn measures(view: &View, impls: &[u32]) -> bool {
    let mut names = HashSet::new();
    for block in impls {
        for node in view.below(*block).filter(|node| view.kind(*node) == "let_declaration") {
            let (Some(pattern), Some(value)) = (view.field(node, "pattern"), view.field(node, "value")) else {
                continue;
            };
            if is_reading(view, value) {
                names.extend(bound(view, pattern));
            }
        }
    }
    if names
        .iter()
        .any(|name| name.contains("start") || name.contains("begin"))
    {
        return true;
    }
    let spans = span_names(view);
    impls.iter().any(|block| {
        let subtracted = view
            .below(*block)
            .filter(|node| view.kind(*node) == "binary_expression")
            .any(|node| {
                let (Some(left), Some(right)) = (view.field(node, "left"), view.field(node, "right")) else {
                    return false;
                };
                let readings = (reads_clock(view, left, &names), reads_clock(view, right, &names));
                OPERATORS.contains(&operator(view, node))
                    && match readings {
                        (true, true) => true,
                        (true, false) => !is_span(view, right, &spans),
                        (false, true) => !is_span(view, left, &spans),
                        (false, false) => false,
                    }
            });
        subtracted
            || calls(view, *block).into_iter().any(|call| {
                callee(view, call) == Some("elapsed")
                    || callee(view, call).is_some_and(|name| SINCE.contains(&name))
                        && !arguments(view, call)
                            .into_iter()
                            .any(|part| view.text(part).ends_with("UNIX_EPOCH"))
                        && (receiver(view, call).is_some_and(|on| reads_clock(view, on, &names))
                            || arguments(view, call)
                                .into_iter()
                                .any(|part| reads_clock(view, part, &names)))
            })
    })
}
