//! FindAssertionsWithSideEffects, measured on test code. In the condition of an `assert`, not its message:
//! - ASE_ASSERTION_WITH_SIDE_EFFECT: a store to a field, or to a local variable of type `int`, `short`, `byte`,
//!   `char` or `boolean`; an array element, or a local of another type, does not count.
//! - ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD: a call of an instance method, of any class, whose name starts with one of
//!   `CHANGES`; what the method does is not looked at. A call on a record, an enum or one of `VALUES` does not count.
//!
//! Priority 3, once per method and line. The hardened engine leaves out `assert on = true`, which only asks whether
//! assertions run, and a call whose first word is not the verb itself, such as `address()` or `deletedKeys()`.
use super::super::fields::field_key;
use super::super::idioms::Compiled;
use super::super::taint::lines::{after, line};
use super::super::{Context, hardened, place};
use super::{inside, operand};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const EXPRESSION: &str = "ASE_ASSERTION_WITH_SIDE_EFFECT";
pub const METHOD: &str = "ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD";
const CHANGES: &[&str] = &[
    "add", "append", "clear", "delete", "dequeue", "enqueue", "insert", "pop", "push", "put", "remove", "replace",
    "set", "write",
];
/// The JDK classes with a method of such a name that SpotBugs does not report.
const VALUES: &[&str] = &[
    "java.io.File",
    "java.lang.Appendable",
    "java.lang.Module",
    "java.lang.ModuleLayer.Controller",
    "java.lang.String",
    "java.lang.constant.MethodTypeDesc",
    "java.math.BigDecimal",
    "java.math.BigInteger",
    "java.nio.Buffer",
    "java.nio.channels.NetworkChannel",
    "java.nio.file.attribute.AclEntry.Builder",
    "java.time.Duration",
    "java.time.Period",
    "java.time.temporal.ChronoUnit",
    "java.util.Calendar.Builder",
    "java.util.Locale.Builder",
    "java.util.StringJoiner",
    "java.util.stream.DoubleStream.Builder",
    "java.util.stream.IntStream.Builder",
    "java.util.stream.LongStream.Builder",
    "java.util.stream.Stream.Builder",
];
const WHOLE: &[&str] = &["int", "short", "byte", "char", "boolean"];

/// Whether the verb is the first word of the name, `add` in `addAll` but not in `address`.
fn whole_word(name: &str, verb: &str) -> bool {
    let rest = &name[verb.len()..];
    !rest.starts_with(|next: char| next.is_lowercase())
}

fn is_value(context: &Context, class: &str) -> bool {
    let info = context.resolver.index.get(class);
    VALUES.contains(&class)
        || info.is_some_and(|info| info.record_components.is_some() || info.enum_constants.is_some())
}

fn changes(context: &Context, node: Node) -> bool {
    let Some(name) = node.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let verb = CHANGES.iter().find(|verb| name.starts_with(**verb));
    verb.is_some_and(|verb| !hardened() || whole_word(name, verb))
        && context
            .resolver
            .resolve_call(node)
            .is_none_or(|call| !call.method.is_static && !is_value(context, &call.declaring))
}

/// Whether an assertion is `assert on = true` as a whole.
fn asks(context: &Context, node: Node, conditions: &[Node]) -> bool {
    let part = |field: &str| node.child_by_field_name(field);
    conditions.iter().any(|condition| unwrap(*condition) == node)
        && part("operator").is_some_and(|operator| context.text(operator) == "=")
        && part("right").is_some_and(|value| unwrap(value).kind() == "true")
}

fn stores(context: &Context, node: Node, conditions: &[Node]) -> bool {
    let target = match node.kind() {
        "assignment_expression" => node.child_by_field_name("left"),
        _ => operand(node),
    };
    let Some(target) = target.map(unwrap) else { return false };
    if target.kind() == "array_access" || (hardened() && asks(context, node, conditions)) {
        return false;
    }
    field_key(context, target).is_some()
        || matches!(context.resolver.type_of(target), Some(Type::Primitive(kind)) if WHOLE.contains(&kind))
}

pub fn check<'a>(context: &Context<'a>, method: &Compiled<'a>, conditions: &[Node<'a>]) {
    let label = &method.label;
    let mut found = Vec::new();
    let mut report = |pattern: &'static str, node: Node, at: usize, what: &str, skipped: &str| {
        if found.contains(&(pattern, at)) {
            return;
        }
        found.push((pattern, at));
        let message = format!(
            "The {what} in assertion at {label} may produce a side effect. If assertions are disabled, the {skipped} \
             won't get executed and the result of the method might change."
        );
        context.report_listed(
            pattern,
            node,
            at,
            message,
            place::function(label),
            3,
            vec![label.clone()],
        );
    };
    for node in conditions.iter().flat_map(|condition| inside(method, *condition)) {
        match node.kind() {
            "method_invocation" if changes(context, node) => {
                report(METHOD, node, line(context, node), "method called", "method invocation");
            }
            "assignment_expression" | "update_expression" if stores(context, node, conditions) => {
                report(EXPRESSION, node, after(context, node), "expression used", "expression");
            }
            _ => {}
        }
    }
}
