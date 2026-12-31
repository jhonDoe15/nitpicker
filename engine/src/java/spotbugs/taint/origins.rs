//! What the hardened engine leaves out of PERMISSIVE_CORS: an origin sent back only once it was looked up, as in
//! `if (ALLOWED.contains(origin)) { response.setHeader("Access-Control-Allow-Origin", origin); }`. The call must hold
//! whenever the header is set, so one under `!` or `||`, or one that only asks whether there is a value, does not count.
use crate::engine::source::parent;
use crate::java::helpers::arguments;
use crate::java::spotbugs::{Context, hardened};
use crate::java::types::expr::unwrap;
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

/// Whether a result may be served as HTML: its content type is `text/html` in any case, or not a constant.
pub fn renders(context: &Context, call: Node) -> bool {
    let given = arguments(call).first().copied();
    given
        .and_then(|kind| context.resolver.constant_string(unwrap(kind)))
        .is_none_or(|kind| kind.eq_ignore_ascii_case("text/html"))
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
