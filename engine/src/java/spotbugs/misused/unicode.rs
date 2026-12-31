//! ImproperHandlingUnicodeDetector, measured on test code: each call of `String.equalsIgnoreCase`,
//! `Normalizer.normalize`, `IDN.toASCII` and `URI.toASCIIString` is IMPROPER_UNICODE, priority 3. A call of
//! `String.toLowerCase` or `String.toUpperCase` is one too when the same method calls `String.equals` or
//! `String.indexOf` anywhere, on whatever text; javac writes `String.equals` for a `switch` over text. A method
//! reference is no call. Once per line and method.
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line as invoke_line;
use super::super::{Context, place};
use crate::engine::source::{children, walk};
use tree_sitter::Node;

pub const PATTERN: &str = "IMPROPER_UNICODE";
pub const MARKS: &[&str] = &["Case", "normalize", "toASCII"];

const ALONE: &[(&str, &str)] = &[
    ("java.lang.String", "equalsIgnoreCase"),
    ("java.text.Normalizer", "normalize"),
    ("java.net.IDN", "toASCII"),
    ("java.net.URI", "toASCIIString"),
];
const FOLDS: &[&str] = &["toLowerCase", "toUpperCase"];
const COMPARES: &[&str] = &["equals", "indexOf"];

fn calls(context: &Context, own: &str, node: Node, wanted: impl Fn(&str, &str) -> bool, names: &[&str]) -> bool {
    let Some(name) = node
        .child_by_field_name("name")
        .filter(|_| node.kind() == "method_invocation")
    else {
        return false;
    };
    let name = context.text(name);
    names.contains(&name) && owner(context, own, node).is_some_and(|owner| wanted(&owner, name))
}

fn owner(context: &Context, own: &str, node: Node) -> Option<String> {
    let call = context.resolver.resolve_call(node)?;
    if call.method.is_static {
        Some(call.declaring)
    } else {
        written_owner(context, own, node)
    }
}

/// Whether a `switch` compares text: one over a `String` with a label for a value.
fn text_switch(context: &Context, node: Node) -> bool {
    let over_text = node.kind() == "switch_expression"
        && node
            .child_by_field_name("condition")
            .and_then(|condition| condition.named_child(0))
            .is_some_and(|value| context.resolver.type_is(value, "java.lang.String"));
    over_text
        && node
            .child_by_field_name("body")
            .map_or_default(children)
            .into_iter()
            .flat_map(children)
            .any(|part| part.kind() == "switch_label" && labels_value(part))
}

fn labels_value(label: Node) -> bool {
    let mut pattern = false;
    walk(label, |part| pattern |= part.kind() == "type_pattern");
    label.named_child_count() > 0 && !pattern
}

pub fn check(context: &Context, own: &str, method: &Compiled) {
    let text = |owner: &str, _: &str| owner == "java.lang.String";
    let folds: Vec<Node> = method
        .nodes
        .iter()
        .copied()
        .filter(|node| calls(context, own, *node, text, FOLDS))
        .collect();
    let compared = !folds.is_empty()
        && method
            .nodes
            .iter()
            .any(|node| calls(context, own, *node, text, COMPARES) || text_switch(context, *node));
    let alone: Vec<&str> = ALONE.iter().map(|(_, name)| *name).collect();
    let listed = |owner: &str, name: &str| ALONE.contains(&(owner, name));
    let mut lines = Vec::new();
    for node in method.nodes.iter().copied() {
        if !(compared && folds.contains(&node)) && !calls(context, own, node, listed, &alone) {
            continue;
        }
        let line = invoke_line(context, node);
        if lines.contains(&line) {
            continue;
        }
        lines.push(line);
        let message =
            "Improper handling of Unicode transformations such as case mapping and normalization.".to_string();
        context.report_listed(
            PATTERN,
            node,
            line,
            message,
            place::function(&method.label),
            3,
            Vec::new(),
        );
    }
}
