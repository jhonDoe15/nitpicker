//! SpringUnvalidatedRedirectDetector: in a class with a request mapping method, `"redirect:"` joined to a value that
//! is no constant, by `+` or `StringBuilder.append`, in any method of the class. `new StringBuilder("redirect:")`,
//! `concat` and a longer prefix such as `"redirect:/"` are not reported, as by FindSecBugs.
//!
//! Known upstream bug, not copied: FindSecBugs sees only the `append` form, so it misses every `+` compiled for Java 9
//! or later. Known difference: with hardening, a `+` of the prefix and whole or decimal numbers alone is not reported.
use super::super::idioms::Compiled;
use super::super::taint::lines::{appended, line as invoke_line};
use super::super::{Context, hardened};
use super::Found;
use super::constants::{compile_time, literal};
use crate::engine::source::named_children;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

const PATTERN: &str = "SPRING_UNVALIDATED_REDIRECT";
pub const PATTERNS: &[&str] = &[PATTERN];
pub const MARKS: &[&str] = &["Mapping"];

const PREFIX: &str = "redirect:";
const NUMBERS: &[&str] = &[
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Integer",
    "java.lang.Long",
];
const MESSAGE: &str = "The following redirection could be used by an attacker to redirect users to a phishing \
                       website. (in the context of a Spring application)";

fn joins(context: &Context, node: Node) -> bool {
    node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "+")
        && context.resolver.type_is(node, "java.lang.String")
}

/// The operands of a `+` of strings as javac appends them: a constant part is one operand.
fn operands<'a>(context: &Context, node: Node<'a>, out: &mut Vec<Node<'a>>) {
    let node = unwrap(node);
    if compile_time(context, node).is_none() && joins(context, node) {
        for side in ["left", "right"] {
            if let Some(part) = node.child_by_field_name(side) {
                operands(context, part, out);
            }
        }
    } else {
        out.push(node);
    }
}

fn is_prefix(context: &Context, node: Node) -> bool {
    compile_time(context, node).as_deref() == Some(PREFIX)
}

fn number(context: &Context, node: Node) -> bool {
    match context.resolver.type_of(node) {
        Some(Type::Primitive(kind)) => kind != "char" && kind != "boolean",
        Some(Type::Class(class, _)) => NUMBERS.contains(&class.as_str()),
        _ => false,
    }
}

/// The line of the `append` of the prefix in a `+` or `+=`, when the whole is no constant.
fn concatenated(context: &Context, node: Node) -> Option<usize> {
    let mut parts = Vec::new();
    match node.kind() {
        "binary_expression" if joins(context, node) => {
            let outer = node.parent().is_some_and(|around| joins(context, around));
            if outer || compile_time(context, node).is_some() {
                return None;
            }
            operands(context, node, &mut parts);
        }
        "assignment_expression" => {
            let added = node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "+=");
            if added && let Some(right) = node.child_by_field_name("right") {
                operands(context, right, &mut parts);
            }
        }
        _ => return None,
    }
    let at = parts.iter().position(|part| is_prefix(context, *part))?;
    if parts.iter().all(|part| literal(context, *part)) && node.kind() == "binary_expression" {
        return None;
    }
    let numbers = parts
        .iter()
        .enumerate()
        .all(|(index, part)| index == at || number(context, *part));
    if hardened() && node.kind() == "binary_expression" && numbers {
        return None;
    }
    Some(appended(context, parts[at]))
}

fn appends(context: &Context, node: Node) -> Option<usize> {
    let name = node
        .child_by_field_name("name")
        .filter(|_| node.kind() == "method_invocation")?;
    let arguments = node.child_by_field_name("arguments").map_or_default(named_children);
    let prefixed = context.text(name) == "append" && arguments.len() == 1 && is_prefix(context, arguments[0]);
    let builder = prefixed
        && node
            .child_by_field_name("object")
            .is_some_and(|object| context.resolver.type_is(object, "java.lang.StringBuilder"));
    builder.then(|| invoke_line(context, node))
}

pub fn check<'a>(context: &Context<'a>, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    for node in method.nodes.iter().copied() {
        if let Some(line) = appends(context, node).or_else(|| concatenated(context, node)) {
            found.push(Found::new(PATTERN, node, line, MESSAGE));
        }
    }
}
