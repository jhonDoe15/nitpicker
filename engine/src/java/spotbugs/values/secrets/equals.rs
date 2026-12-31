//! Two FindSecBugs detectors that report HARD_CODE_PASSWORD at priority 2 on the calling method, from lab runs:
//! - HardcodedPasswordEqualsDetector: `String.equals(Object)` between a non-empty constant (as `named::constant` sees
//!   one) and a value that comes from a local or parameter whose name holds `password` or `pwd` in any case, on
//!   either side. The value may be copied through other locals, read from an array, or handed on by a JDK call as
//!   the taint table (`jdk-taint.tsv`) says its result comes from the receiver or an argument (`trim()`,
//!   `String.valueOf(Object)`, `concat(..)`; not `Map.get(key)`, `valueOf(int)` or methods without a row). A string
//!   `+` hands it on only for release 8 and older, where javac appends to a `StringBuilder`, and not from a primitive
//!   side. A field, a getter, `equalsIgnoreCase`, `contentEquals`, `Objects.equals`, `""` and `null` are quiet. One
//!   row per line of a method.
//! - JschPasswordDetector: the last argument of `com.jcraft.jsch.JSch.addIdentity` with two or more parameters,
//!   the passphrase: a constant `String`, or for a `byte[]` passphrase `getBytes()` of a constant (also through a
//!   local). `getBytes(Charset)`, an array literal and a `byte[]` constant field are quiet.
use super::named::constant;
use crate::java::helpers::arguments;
use crate::java::spotbugs::taint::{THIS, jdk};
use crate::java::spotbugs::{Context, observed, returns};
use crate::java::types::expr::{Binding, unwrap};
use tree_sitter::Node;

const DEPTH: usize = 4;

fn filled(context: &Context, node: Node) -> bool {
    folded(context, node, 0).is_some_and(|text| !text.is_empty())
}

/// A constant, also one javac folds from a string and a number, `"x" + 1`.
fn folded(context: &Context, node: Node, depth: usize) -> Option<String> {
    let node = unwrap(node);
    if let Some(text) = constant(context, node, 0) {
        return Some(text);
    }
    match node.kind() {
        "decimal_integer_literal" => context
            .text(node)
            .trim_end_matches(['l', 'L'])
            .replace('_', "")
            .parse::<i64>()
            .ok()
            .map(|number| number.to_string()),
        "true" | "false" => Some(context.text(node).to_string()),
        "binary_expression"
            if depth < DEPTH
                && node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "+")
                && string(context, node) =>
        {
            let left = folded(context, node.child_by_field_name("left")?, depth + 1)?;
            let right = folded(context, node.child_by_field_name("right")?, depth + 1)?;
            crate::java::types::constant::joined(&left, &right)
        }
        _ => None,
    }
}

/// Whether `a.equals(b)` compares a password-named value with a constant.
pub fn compares(context: &Context, node: Node, declaring: &str, parameters: &[&str]) -> bool {
    if declaring != "java.lang.String" || parameters != ["java.lang.Object"] {
        return false;
    }
    let given = arguments(node);
    let (Some(object), [argument]) = (node.child_by_field_name("object"), given.as_slice()) else {
        return false;
    };
    let argument = *argument;
    (filled(context, argument) && named(context, object, 0, password_name))
        || (filled(context, object) && named(context, argument, 0, password_name))
}

fn string(context: &Context, node: Node) -> bool {
    context
        .resolver
        .type_of(node)
        .is_some_and(|kind| kind.name() == "java.lang.String")
}

fn password_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("password") || lower.contains("pwd")
}

/// Whether a value comes from a local or parameter named like a password.
pub fn named(context: &Context, node: Node, depth: usize, like: fn(&str) -> bool) -> bool {
    let node = unwrap(node);
    if depth > DEPTH {
        return false;
    }
    match node.kind() {
        "identifier" => match context.resolver.binding(node, context.text(node)) {
            Some(Binding::Local(_)) => {
                like(context.text(node))
                    || observed::local_values(context, node, context.text(node))
                        .into_iter()
                        .any(|value| named(context, value, depth + 1, like))
            }
            _ => false,
        },
        "method_invocation" | "object_creation_expression" => passes(context, node, depth, like),
        "array_access" => node
            .child_by_field_name("array")
            .is_some_and(|array| named(context, array, depth + 1, like)),
        "binary_expression" => {
            let plus = node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "+");
            plus && string(context, node)
                && context.resolver.index.source_level < 9
                && ["left", "right"].iter().any(|side| {
                    node.child_by_field_name(side)
                        .is_some_and(|side| !primitive(context, side) && named(context, side, depth + 1, like))
                })
        }
        "cast_expression" => node
            .child_by_field_name("value")
            .is_some_and(|value| named(context, value, depth + 1, like)),
        _ => false,
    }
}

fn primitive(context: &Context, node: Node) -> bool {
    context
        .resolver
        .type_of(node)
        .is_none_or(|kind| matches!(kind, crate::java::types::model::Type::Primitive(_)))
}

/// Whether a JDK call hands on a named value: the taint table says which of the receiver and the arguments its
/// result comes from; a method without a row hands on nothing.
fn passes(context: &Context, node: Node, depth: usize, like: fn(&str) -> bool) -> bool {
    let creation = node.kind() == "object_creation_expression";
    let call = if creation {
        context.resolver.resolve_constructor(node)
    } else {
        context.resolver.resolve_call(node)
    };
    let Some(call) = call else { return false };
    let listed: Vec<String> = call.method.parameters.iter().map(|kind| kind.erased().name()).collect();
    let (on, name) = if creation {
        (call.declaring.clone(), "<init>")
    } else {
        (returns::made_on(context, &call), call.method.name.as_str())
    };
    let Some(row) = jdk::row(context.resolver.index, &on, name, &listed.join(","), None) else {
        return false;
    };
    let bits = row.result.params;
    let receiver = bits & THIS != 0
        && node
            .child_by_field_name("object")
            .is_some_and(|object| named(context, object, depth + 1, like));
    let last = listed.len().saturating_sub(1);
    receiver
        || arguments(node).into_iter().enumerate().any(|(at, argument)| {
            let position = if listed.get(last).is_some_and(|kind| kind.ends_with("[]")) {
                at.min(last)
            } else {
                at
            };
            position < 63 && bits & (1 << position) != 0 && named(context, argument, depth + 1, like)
        })
}

/// Whether a JSch `addIdentity` call is handed a hard-coded passphrase.
pub fn jsch(context: &Context, node: Node, parameters: &[&str]) -> bool {
    let given = arguments(node);
    let (Some(last), Some(kind)) = (given.last(), parameters.last()) else {
        return false;
    };
    if parameters.len() < 2 || parameters.len() != given.len() {
        return false;
    }
    match *kind {
        "java.lang.String" => constant(context, *last, 0).is_some(),
        "byte[]" => bytes(context, *last, 0),
        _ => false,
    }
}

/// `getBytes()` of a constant, also through a local that every path gives one.
fn bytes(context: &Context, node: Node, depth: usize) -> bool {
    let node = unwrap(node);
    if depth > DEPTH {
        return false;
    }
    match node.kind() {
        "method_invocation" => {
            let plain = node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "getBytes")
                && arguments(node).is_empty();
            plain
                && node
                    .child_by_field_name("object")
                    .is_some_and(|object| constant(context, object, 0).is_some())
        }
        "identifier"
            if matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Local(_))
            ) =>
        {
            let given = observed::local_values(context, node, context.text(node));
            !given.is_empty() && given.into_iter().all(|value| bytes(context, value, depth + 1))
        }
        _ => false,
    }
}
