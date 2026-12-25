//! XmlDecoderDetector, measured on test code: each constructor call of `java.beans.XMLDecoder` is XML_DECODER,
//! priority 1, whatever its arguments and where it is read. A call is a `new` of the class itself (also in a lambda
//! and in an initializer), an anonymous class of it (its constructor makes the call), or a direct subclass's
//! constructor calling `super(..)`; a subclass's own `new` is not one. Once per method and line.
use super::super::idioms::Compiled;
use super::super::statements::random::super_calls;
use super::super::taint::lines::line as invoke_line;
use super::super::{Context, names, place};
use crate::engine::source::children;
use tree_sitter::Node;

pub const DECODER: &str = "XML_DECODER";
const CLASS: &str = "java.beans.XMLDecoder";
const MESSAGE: &str = "It is not safe to use an XMLDecoder to parse user supplied data";

fn report(context: &Context, at: Node, line: usize, label: &str, seen: &mut Vec<(String, usize)>) {
    if seen.iter().any(|(known, on)| known == label && *on == line) {
        return;
    }
    seen.push((label.to_string(), line));
    context.report_listed(
        DECODER,
        at,
        line,
        MESSAGE.to_string(),
        place::function(label),
        1,
        Vec::new(),
    );
}

pub fn check(context: &Context, class: Node, methods: &[Compiled]) {
    let mut seen = Vec::new();
    for (at, label) in super_calls(context, class, CLASS) {
        report(context, at, context.line(at), &label, &mut seen);
    }
    for method in methods {
        for node in method
            .nodes
            .iter()
            .copied()
            .filter(|node| node.kind() == "object_creation_expression")
        {
            let made = node
                .child_by_field_name("type")
                .and_then(|written| context.resolver.type_node(written));
            if made.is_none_or(|made| made.name() != CLASS) {
                continue;
            }
            let line = invoke_line(context, node);
            if !children(node).into_iter().any(|part| part.kind() == "class_body") {
                report(context, node, line, &method.label, &mut seen);
            } else if let Some(inner) = context.resolver.scope.names.get(&node.id()) {
                report(context, node, line, &names::anonymous(context, inner, node), &mut seen);
            }
        }
    }
}
