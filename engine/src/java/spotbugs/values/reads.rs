//! SR_NOT_CHECKED and RR_NOT_CHECKED (ReadReturnShouldBeChecked): the code drops the result of a call that may skip or
//! read fewer bytes or characters than asked for. A skip is `skip(long)` or `skipBytes(int)` made on a subtype of
//! `InputStream`, `Reader` or `DataInput`; a read is `read(byte[])` or `read(byte[], int, int)` made on a subtype of
//! `InputStream` or `DataInput`, or `read(char[])` or `read(char[], int, int)` made on a subtype of `Reader`. The class
//! is the one the compiled call is made on, the type of the receiver. Nothing on a `ByteArrayInputStream`, and no skip
//! on an `ImageInputStream`. A skip on a `BufferedInputStream` is priority 1, a read in a method that asked a stream's
//! `available()` or a `File`'s `length()` before it priority 3 (see `measured_before`; reported only with
//! `--spotbugs-low-priority`), everything else priority 2.
//! Each called method is reported once per method, on the first one's line.
use super::super::{Context, place, returns};
use crate::engine::source::{named_children, parent};
use crate::java::types::model::Type;
use std::collections::HashSet;
use tree_sitter::Node;

pub const SKIP: &str = "SR_NOT_CHECKED";
pub const READ: &str = "RR_NOT_CHECKED";

const INPUT: &str = "java.io.InputStream";
const READER: &str = "java.io.Reader";
const DATA: &str = "java.io.DataInput";

fn array_of(kind: &Type, element: &'static str) -> bool {
    matches!(kind, Type::Array(inner) if **inner == Type::Primitive(element))
}

/// The pattern a dropped call falls under, from its name, its erased parameters and the class it is made on.
fn pattern_of(context: &Context, name: &str, parameters: &[Type], on: &str) -> Option<&'static str> {
    let index = context.resolver.index;
    let under = |of: &str| index.is_subtype(on, of);
    if under("java.io.ByteArrayInputStream") {
        return None;
    }
    let int = Type::Primitive("int");
    let ranged = |element: &'static str| match parameters {
        [one] => array_of(one, element),
        [one, two, three] => array_of(one, element) && *two == int && *three == int,
        _ => false,
    };
    match name {
        "skip" if parameters == [Type::Primitive("long")] => (!under("javax.imageio.stream.ImageInputStream")
            && (under(INPUT) || under(READER) || under(DATA)))
        .then_some(SKIP),
        "skipBytes" if parameters == [int.clone()] => (!under("javax.imageio.stream.ImageInputStream")
            && (under(INPUT) || under(READER) || under(DATA)))
        .then_some(SKIP),
        "read" if ranged("byte") => (under(INPUT) || under(DATA)).then_some(READ),
        "read" if ranged("char") => under(READER).then_some(READ),
        _ => None,
    }
}

/// Whether a call comes before the end of the read in the class file. That is source order, except that javac puts
/// the update clauses of a `for` loop after its body: a call in the update of a loop whose body holds the read comes
/// after it, and a call in the body comes before a read in the update.
fn compiled_before(call: Node, read: Node) -> bool {
    let within =
        |inner: Node, outer: Node| outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte();
    let mut at = call;
    while let Some(above) = parent(at) {
        at = above;
        let Some(body) = above
            .child_by_field_name("body")
            .filter(|_| above.kind() == "for_statement")
        else {
            continue;
        };
        let mut cursor = above.walk();
        let updates: Vec<Node> = above.children_by_field_name("update", &mut cursor).collect();
        let updated = |node: Node| updates.iter().any(|update| within(node, *update));
        if updated(call) && within(read, body) {
            return false;
        }
        if updated(read) && within(call, body) {
            return true;
        }
    }
    call.start_byte() < read.end_byte()
}

/// Whether the method calls `available()` of an `InputStream` or `length()` of a `java.io.File` before the read ends,
/// its own arguments included: SpotBugs 4.9.8 then reports the read at priority 3, as measured on test code, wherever
/// the call sits before it (another statement, another branch, a buffer or a length argument) and whatever stream or
/// file it asks. A call after the read does not count, and a buffer of a constant, parameter, `size()`,
/// `String.length()` or `Files.size` length stays at priority 2. A lambda or a class body inside the method is a
/// method of its own in the class file, so a call there does not count. Before and after follow the compiled order
/// (`compiled_before`).
fn measured_before<'a>(context: &Context<'a>, read: Node<'a>) -> bool {
    let own = |kind: &str| {
        matches!(
            kind,
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body"
        )
    };
    let mut body = read;
    while let Some(above) = parent(body).filter(|above| !own(above.kind())) {
        body = above;
    }
    let nested = |mut node: Node<'a>| {
        while let Some(above) = parent(node).filter(|above| *above != body) {
            if own(above.kind()) {
                return true;
            }
            node = above;
        }
        false
    };
    let index = context.resolver.index;
    let mut found = false;
    crate::engine::source::walk(body, |node| {
        let bare = node
            .child_by_field_name("arguments")
            .is_some_and(|listed| named_children(listed).is_empty());
        if found || node.kind() != "method_invocation" || !bare || !compiled_before(node, read) || nested(node) {
            return;
        }
        let name = node
            .child_by_field_name("name")
            .map(|name| context.text(name))
            .unwrap_or_default();
        found = context.resolver.resolve_call(node).is_some_and(|call| match name {
            "available" => index.is_subtype(&call.declaring, INPUT),
            "length" => call.declaring == "java.io.File",
            _ => false,
        });
    });
    found
}

pub fn reads(context: &Context) {
    if !context.wants(&[SKIP, READ]) {
        return;
    }
    let package = context.resolver.scope.package.clone();
    let mut seen = HashSet::new();
    for dropped in returns::dropped_calls(context) {
        let call = &dropped.call;
        let through_super = dropped
            .node
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "super");
        if dropped.node.kind() != "method_invocation" || call.method.is_static || through_super {
            continue;
        }
        let on = returns::made_on(context, call);
        let Some(pattern) = pattern_of(context, &call.method.name, &call.method.parameters, &on) else {
            continue;
        };
        let buffered = pattern == SKIP
            && call.method.name == "skip"
            && context.resolver.index.is_subtype(&on, "java.io.BufferedInputStream");
        let priority = if buffered {
            1
        } else if pattern == READ && measured_before(context, dropped.node) {
            3
        } else {
            2
        };
        if priority == 3 && !crate::engine::settings::on("--spotbugs-low-priority") {
            continue;
        }
        let binary = super::super::names::binary(context, &on);
        let listed = call
            .method
            .parameters
            .iter()
            .map(|kind| super::super::names::simple(context, kind))
            .collect::<Vec<_>>()
            .join(", ");
        let full = format!("{binary}.{}({listed})", call.method.name);
        let caller = crate::java::types::scope::enclosing_types(context.resolver.scope, dropped.node)
            .first()
            .map(|own| super::super::names::binary(context, own))
            .unwrap_or_default();
        let shown = format!("{}{}({listed})", returns::relative(&caller, &binary), call.method.name);
        for label in &dropped.labels {
            if !seen.insert((label.clone(), full.clone())) {
                continue;
            }
            let message = format!("{label} ignores result of {full}");
            let symbol = format!("{}|{package}@{shown}", place::function(&full));
            context.report_listed(
                pattern,
                dropped.node,
                dropped.line,
                message,
                symbol,
                priority,
                vec![label.clone(), full.clone()],
            );
        }
    }
}
