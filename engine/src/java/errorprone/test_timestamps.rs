//! Default-zone timestamps that a test only stores as a payload, which JavaTimeDefaultTimeZone leaves alone (#4065).
use super::Context;
use super::positions::arguments;
use super::symbol_key::{declared_key, reference_key};
use crate::engine::source::parent;
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The classes whose `now()` is a timestamp rather than a date.
pub const TIMESTAMPS: [&str; 5] = ["java.time.LocalDateTime", "java.time.LocalTime", "java.time.OffsetDateTime", "java.time.OffsetTime", "java.time.ZonedDateTime"];

/// Steps that take a date out of a timestamp or compare it: their answer can flip with the host zone near midnight.
const ZONE_SENSITIVE: [&str; 13] =
    ["toLocalDate", "getDayOfWeek", "getDayOfMonth", "getDayOfYear", "getMonth", "getMonthValue", "getYear", "isBefore", "isAfter", "isEqual", "equals", "compareTo", "until"];

/// The outermost call of the chain a value starts (`now().plusHours(1)`).
fn chain_end(value: Node) -> Node {
    let mut end = value;
    while let Some(next) = parent(end).filter(|next| next.kind() == "method_invocation" && next.child_by_field_name("object").is_some_and(|object| object.id() == end.id())) {
        end = next;
    }
    end
}

/// Whether a step of the chain above `value`, up to `end`, reads a date, compares, or takes an explicit zone
/// (`.atZone(ZoneOffset.UTC)`), which mixes the host zone with another.
fn zone_sensitive(context: &Context, value: Node, end: Node) -> bool {
    let mut current = value;
    let mut sensitive = false;
    while current.id() != end.id() {
        let Some(next) = parent(current) else { break };
        let name = next.child_by_field_name("name").map_or("", |name| context.text(name));
        let zoned = arguments(next).iter().any(|arg| matches!(context.resolver.type_of(*arg), Some(Type::Class(class, _)) if context.resolver.index.is_subtype(&class, "java.time.ZoneId")));
        sensitive |= ZONE_SENSITIVE.contains(&name) || zoned;
        current = next;
    }
    sensitive
}

/// Whether a value goes straight into a new object, a builder step (an instance call that returns its own receiver
/// type) or a `void` setter: the test keeps it as a payload. Any other call may read a date from it or compare it.
fn stored(context: &Context, value: Node) -> bool {
    let Some(holder) = parent(value).filter(|list| list.kind() == "argument_list").and_then(parent) else { return false };
    match holder.kind() {
        "object_creation_expression" => true,
        "method_invocation" => context.resolver.resolve_call(holder).is_some_and(|call| {
            let fluent = !call.method.is_static && call.method.returns.erased().name() == call.receiver.erased().name();
            fluent || (call.method.returns == Type::Primitive("void") && call.method.name.starts_with("set"))
        }),
        _ => false,
    }
}

/// Whether a value read from `start` is only stored as a payload, with no date read, comparison or zone in between.
fn payload(context: &Context, start: Node) -> bool {
    let end = chain_end(start);
    !zone_sensitive(context, start, end) && stored(context, end)
}

/// Whether `now()` in a test is only a payload: stored directly, or kept in a local whose every read is stored.
pub fn only_payload(context: &Context, call: Node) -> bool {
    let end = chain_end(call);
    if zone_sensitive(context, call, end) {
        return false;
    }
    if stored(context, end) {
        return true;
    }
    let Some(declarator) = parent(end).filter(|holder| holder.kind() == "variable_declarator") else { return false };
    let Some(scope) = parent(declarator).filter(|statement| statement.kind() == "local_variable_declaration").and_then(parent) else { return false };
    let (Some(key), Some(name)) = (declared_key(context, declarator), declarator.child_by_field_name("name")) else { return false };
    let mut reads = 0;
    let mut opaque = true;
    crate::engine::source::walk(scope, |part| {
        if part.kind() == "identifier" && part.id() != name.id() && reference_key(context, part).is_some_and(|found| found == key) {
            reads += 1;
            opaque &= payload(context, part);
        }
    });
    reads > 0 && opaque
}
