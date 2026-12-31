//! What the hardened engine leaves out of PERMISSIVE_CORS: an origin sent back only once it was looked up, as in
//! `if (ALLOWED.contains(origin)) { response.setHeader("Access-Control-Allow-Origin", origin); }`. The call must hold
//! whenever the header is set, so one under `!` or `||`, or one that only asks whether there is a value, does not count.
use crate::engine::source::parent;
use crate::java::helpers::arguments;
use crate::java::spotbugs::{Context, hardened, observed};
use crate::java::types::expr::{Binding, unwrap};
use tree_sitter::Node;

const BODIES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "lambda_expression",
    "class_body",
];
const LOOKS_UP: &[&str] = &["contains", "containsKey"];
const COMPARES: &[&str] = &["equals", "equalsIgnoreCase", "matches"];

fn is_named(context: &Context, node: Node, name: &str) -> bool {
    let node = unwrap(node);
    node.kind() == "identifier" && context.text(node) == name
}

/// Whether a call decides about the value of a local: it is looked up, compared or handed to a method named for that.
fn decides(context: &Context, call: Node, name: &str) -> bool {
    let Some(method) = call.child_by_field_name("name").map(|method| context.text(method)) else {
        return false;
    };
    let handed = arguments(call)
        .iter()
        .any(|argument| is_named(context, *argument, name));
    let asked = call
        .child_by_field_name("object")
        .is_some_and(|object| is_named(context, object, name));
    let lowered = method.to_lowercase();
    match () {
        () if COMPARES.contains(&method) => handed || asked,
        () if LOOKS_UP.contains(&method) => handed,
        () => handed && ["allow", "trust", "permit"].iter().any(|word| lowered.contains(word)),
    }
}

/// Whether a condition that holds means that such a call held.
fn asks(context: &Context, condition: Node, name: &str) -> bool {
    let condition = unwrap(condition);
    match condition.kind() {
        "method_invocation" => decides(context, condition, name),
        "binary_expression" => {
            let sign = condition.child_by_field_name("operator").map(|sign| context.text(sign));
            let sides = ["left", "right"]
                .iter()
                .filter_map(|side| condition.child_by_field_name(side));
            sign == Some("&&") && sides.into_iter().any(|side| asks(context, side, name))
        }
        _ => false,
    }
}

/// Whether a value is added to a local by `+=`.
fn appended(context: &Context, value: Node) -> bool {
    value.parent().is_some_and(|holder| {
        holder
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "+=")
    })
}

/// The constants a content type may be, when nothing else reaches it.
fn types(context: &Context, node: Node) -> Option<Vec<String>> {
    let node = unwrap(node);
    if node.kind() == "cast_expression" {
        return types(context, node.child_by_field_name("value")?);
    }
    if node.kind() == "null_literal" {
        return Some(vec![String::new()]);
    }
    if let Some(text) = context.resolver.constant_string(node) {
        return Some(vec![text]);
    }
    let parts = match node.kind() {
        "ternary_expression" => ["consequence", "alternative"]
            .iter()
            .map(|arm| node.child_by_field_name(arm))
            .collect::<Option<Vec<_>>>()?,
        "identifier"
            if matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Local(_))
            ) =>
        {
            let values = observed::local_values(context, node, context.text(node));
            if values.iter().any(|value| appended(context, *value)) {
                return None;
            }
            values
        }
        _ => return None,
    };
    if parts.is_empty() {
        return None;
    }
    let each: Option<Vec<Vec<String>>> = parts.into_iter().map(|part| types(context, part)).collect();
    Some(each?.concat())
}

/// Whether a result may be served as HTML: its content type is `text/html` in any case, or not a constant. One of
/// several constants is no finding, whichever they are.
pub fn renders(context: &Context, call: Node) -> bool {
    let Some(found) = arguments(call).first().and_then(|kind| types(context, *kind)) else {
        return true;
    };
    found.iter().all(|kind| kind.eq_ignore_ascii_case("text/html"))
}

pub fn allowed(context: &Context, header: Node) -> bool {
    let value = arguments(header).get(1).copied().map(unwrap);
    let Some(value) = value.filter(|value| hardened() && value.kind() == "identifier") else {
        return false;
    };
    let name = context.text(value);
    let mut at = header;
    while let Some(above) = parent(at).filter(|above| !BODIES.contains(&above.kind())) {
        let inside = above.kind() == "if_statement" && above.child_by_field_name("consequence") == Some(at);
        if inside
            && above
                .child_by_field_name("condition")
                .is_some_and(|condition| asks(context, condition, name))
        {
            return true;
        }
        at = above;
    }
    false
}
