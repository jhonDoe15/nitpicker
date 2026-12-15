//! Default-zone timestamps that a test only stores as a payload, which JavaTimeDefaultTimeZone leaves alone (#4065).
use super::Context;
use super::positions::arguments;
use super::symbol_key::{declared_key, reference_key};
use crate::engine::source::{ancestor, parent, walk};
use crate::java::javac::locals::{declaration, Found};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The classes whose `now()` is a timestamp rather than a date.
pub const TIMESTAMPS: [&str; 5] = ["java.time.LocalDateTime", "java.time.LocalTime", "java.time.OffsetDateTime", "java.time.OffsetTime", "java.time.ZonedDateTime"];

/// Values a test may read back from what it stored: comparing one of them with the stored `now()` mixes host zones.
const READ_BACK: [&str; 6] = ["java.time.LocalDateTime", "java.time.LocalTime", "java.time.OffsetDateTime", "java.time.OffsetTime", "java.time.ZonedDateTime", "java.time.LocalDate"];

/// Packages of assertion libraries: a fluent call there compares its argument, it does not store it.
const ASSERTIONS: [&str; 4] = ["org.assertj.", "org.hamcrest.", "com.google.common.truth.", "org.junit."];

/// Chain steps that keep a timestamp an opaque moment: shifting it by a duration or turning it into an instant.
/// Every other step (a field such as the hour or the date, formatting, `with`, a comparison) answers in the host zone.
fn zone_free(name: &str) -> bool {
    name.starts_with("plus") || name.starts_with("minus") || matches!(name, "toInstant" | "toEpochSecond" | "toEpochMilli" | "getEpochSecond")
}

/// The outermost call of the chain a value starts (`now().plusHours(1)`).
fn chain_end(value: Node) -> Node {
    let mut end = value;
    while let Some(next) = parent(end).filter(|next| next.kind() == "method_invocation" && next.child_by_field_name("object").is_some_and(|object| object.id() == end.id())) {
        end = next;
    }
    end
}

/// Whether a step of the chain above `value`, up to `end`, depends on the host zone or takes an explicit zone
/// (`.atZone(ZoneOffset.UTC)`), which mixes the host zone with another.
fn zone_sensitive(context: &Context, value: Node, end: Node) -> bool {
    let mut current = value;
    let mut sensitive = false;
    while current.id() != end.id() {
        let Some(next) = parent(current) else { break };
        let name = next.child_by_field_name("name").map_or("", |name| context.text(name));
        let zoned = arguments(next).iter().any(|arg| matches!(context.resolver.type_of(*arg), Some(Type::Class(class, _)) if context.resolver.index.is_subtype(&class, "java.time.ZoneId")));
        sensitive |= !zone_free(name) || zoned;
        current = next;
    }
    sensitive
}

/// Whether a value goes straight into a new object, or into a `void` setter or a builder step (an instance call
/// returning its own receiver type) of a class of the run's sources outside the assertion libraries: the test keeps it
/// as a payload. Library calls such as `with` or AssertJ's `isBefore` (which returns `SELF`) compare or combine it.
fn stored(context: &Context, value: Node) -> bool {
    let Some(holder) = parent(value).filter(|list| list.kind() == "argument_list").and_then(parent) else { return false };
    match holder.kind() {
        "object_creation_expression" => true,
        "method_invocation" => context.resolver.resolve_call(holder).is_some_and(|call| {
            let project = context.resolver.index.from_source(&call.declaring) && !ASSERTIONS.iter().any(|package| call.declaring.starts_with(package));
            let fluent = !call.method.is_static && call.method.returns.erased().name() == call.receiver.erased().name();
            project && (fluent || (call.method.returns == Type::Primitive("void") && call.method.name.starts_with("set")))
        }),
        _ => false,
    }
}

/// Whether a value read from `start` is only stored as a payload, with no zone-dependent step in between.
fn payload(context: &Context, start: Node) -> bool {
    let end = chain_end(start);
    !zone_sensitive(context, start, end) && stored(context, end)
}

/// Whether an expression starts from a `now()` call: `now().plusHours(1)` is another stored value, not a read-back.
fn from_now(context: &Context, mut node: Node) -> bool {
    while let Some(object) = node.child_by_field_name("object").filter(|object| node.kind() == "method_invocation" && object.kind() == "method_invocation") {
        node = object;
    }
    node.kind() == "method_invocation" && node.child_by_field_name("name").is_some_and(|name| context.text(name) == "now")
}

/// Whether the test may read a stored timestamp back: somewhere in the method, or in the whole class once the method
/// writes a field, a call or field read yields a date or time that does not start from `now()`.
fn read_back(context: &Context, call: Node) -> bool {
    let Some(method) = ancestor(call, &["method_declaration", "constructor_declaration", "lambda_expression"]) else { return true };
    let mut fields = false;
    let local = |left: Node| left.kind() == "identifier" && matches!(declaration(context.resolver, context.scopes(), left, context.text(left)), Some(Found::Local(_)));
    walk(method, |part| fields |= part.kind() == "assignment_expression" && part.child_by_field_name("left").is_some_and(|left| !local(left)));
    let scope = if fields { ancestor(method, &["class_body"]).unwrap_or(method) } else { method };
    let mut found = false;
    walk(scope, |part| {
        let target = parent(part).filter(|above| above.kind() == "assignment_expression").and_then(|above| above.child_by_field_name("left")).is_some_and(|left| left.id() == part.id());
        let dated = matches!(context.resolver.type_of(part), Some(Type::Class(class, _)) if READ_BACK.contains(&class.as_str()));
        found |= matches!(part.kind(), "method_invocation" | "field_access") && !target && dated && !from_now(context, part);
    });
    found
}

/// Whether `now()` in a test is only a payload: stored directly, or kept in a local whose every read is stored, and
/// never read back for a comparison.
pub fn only_payload(context: &Context, call: Node) -> bool {
    let end = chain_end(call);
    if zone_sensitive(context, call, end) || read_back(context, call) {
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
    walk(scope, |part| {
        if part.kind() == "identifier" && part.id() != name.id() && reference_key(context, part).is_some_and(|found| found == key) {
            reads += 1;
            opaque &= payload(context, part);
        }
    });
    reads > 0 && opaque
}
