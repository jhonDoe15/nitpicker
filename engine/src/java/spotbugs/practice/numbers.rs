//! DM_NUMBER_CTOR, measured on test code: `new` of `Integer`, `Long`, `Short`, `Byte` or `Character` with one value,
//! a string or a primitive, unless javac folds the value to a constant outside -128 to 127, which `valueOf` does not
//! cache either. Once per method and constructor, priority 2, on the line of the constructor call.
//! DM_FP_NUMBER_CTOR (`Double` and `Float`) is priority 3, which a run hides.
use super::super::dumb::numbers::source::called_place;
use super::super::dumb::numbers::values::{local_value, whole};
use super::super::idioms::Compiled;
use super::super::taint::lines::line;
use super::super::{Context, folds, names};
use crate::java::helpers::arguments;
use tree_sitter::Node;

pub const PATTERN: &str = "DM_NUMBER_CTOR";
const BOXES: &[&str] = &[
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
];
const CACHED: std::ops::RangeInclusive<i64> = -128..=127;

fn constant(context: &Context, node: Node) -> Option<i64> {
    let node = local_value(context, node).unwrap_or(node);
    whole(context, node).or_else(|| folds::number(context, node))
}

pub fn check(context: &Context, method: &Compiled) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let mut found = Vec::new();
    for node in method
        .nodes
        .iter()
        .copied()
        .filter(|node| node.kind() == "object_creation_expression")
    {
        let [value] = arguments(node)[..] else { continue };
        let Some(call) = context.resolver.resolve_constructor(node) else {
            continue;
        };
        if !BOXES.contains(&call.declaring.as_str())
            || constant(context, value).is_some_and(|value| !CACHED.contains(&value))
        {
            continue;
        }
        let Some(kind) = call.method.parameters.first().map(|kind| names::simple(context, kind)) else {
            continue;
        };
        let created = format!("{}({kind})", names::short(&call.declaring));
        if found.contains(&created) {
            continue;
        }
        let label = &method.label;
        let cached = format!("{}.valueOf({kind})", names::short(&call.declaring));
        let message = format!("{label} invokes inefficient new {created} constructor; use {cached} instead");
        context.report_listed(
            PATTERN,
            node,
            line(context, node),
            message,
            called_place(context, node, &cached),
            2,
            vec![label.clone(), format!("new {created}"), cached],
        );
        found.push(created);
    }
}
