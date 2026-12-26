//! AnnotationPosition: declaration annotations go before the modifiers, type annotations after them, and doc
//! comments before both.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent};
use crate::java::types::model::target;
use tree_sitter::Node;

mod placing;

use placing::check;
pub use placing::documented;

const CHECK: &str = "AnnotationPosition";
const TYPES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];
const VARIABLES: &[&str] = &[
    "enhanced_for_statement",
    "formal_parameter",
    "spread_parameter",
    "catch_formal_parameter",
    "resource",
    "local_variable_declaration",
    "field_declaration",
    "constant_declaration",
];

/// What the annotations are on: the element kinds of `@Target` that fit it, and whether a type annotation does.
#[derive(Clone, Copy)]
struct Element {
    declared: u16,
    typed: bool,
}

/// A declaration whose annotations and doc comment have a place to stand in.
struct Declared<'a, 't> {
    node: Node<'t>,
    reported: Node<'t>,
    name: Option<&'a str>,
    /// Where its first token starts, and where the tokens end that may stand before its type or name.
    start: usize,
    end: usize,
    /// Where it is reported.
    at: usize,
    /// None for a class, whose annotations all go before the modifiers.
    element: Option<Element>,
}

impl<'a, 't> Declared<'a, 't> {
    fn of(node: Node<'t>, name: Option<&'a str>, (end, at): (usize, usize), element: Option<Element>) -> Self {
        Self {
            node,
            reported: node,
            name,
            start: node.start_byte(),
            end,
            at,
            element,
        }
    }
}

pub fn annotation_position(context: &Context, node: Node) {
    let kind = node.tag();
    if TYPES.contains(&kind) {
        let keyword = children(node)
            .into_iter()
            .find(|part| matches!(part.kind(), "class" | "interface" | "enum" | "record" | "@interface"));
        let end = node
            .child_by_field_name("body")
            .and_then(first_member)
            .unwrap_or(node.end_byte());
        let name = node.child_by_field_name("name").map(|name| context.text(name));
        let at = keyword.map_or(node.start_byte(), |keyword| {
            keyword.start_byte() + usize::from(keyword.kind() == "@interface")
        });
        return handle(context, &Declared::of(node, name, (end, at), None), None);
    }
    match kind {
        "method_declaration" | "annotation_type_element_declaration" => {
            let Some(returned) = node.child_by_field_name("type") else {
                return;
            };
            let name = node.child_by_field_name("name");
            let typed = context.text(returned) != "void";
            let element = Element {
                declared: target::bit("METHOD"),
                typed,
            };
            let place = (
                returned.start_byte(),
                name.map_or(node.start_byte(), |name| name.start_byte()),
            );
            handle(
                context,
                &Declared::of(node, name.map(|name| context.text(name)), place, Some(element)),
                None,
            );
        }
        "constructor_declaration" | "compact_constructor_declaration" => {
            let parameters: Vec<Node> = if kind == "compact_constructor_declaration" {
                parent(node)
                    .and_then(parent)
                    .and_then(|record| record.child_by_field_name("parameters"))
                    .map_or_default(parameters_of)
            } else {
                node.child_by_field_name("parameters").map_or_default(parameters_of)
            };
            let body = node.child_by_field_name("body");
            let end = match parameters.first() {
                Some(first) if first.start_byte() >= node.start_byte() => first.start_byte(),
                Some(_) => node.end_byte(),
                None => body
                    .and_then(|body| {
                        body.named_children(&mut body.walk())
                            .find(|statement| !statement.kind().ends_with("comment"))
                    })
                    .map_or(node.end_byte(), |statement| statement.start_byte()),
            };
            let name = node
                .child_by_field_name("name")
                .map_or(node.start_byte(), |name| name.start_byte());
            let place = (end, name);
            handle(
                context,
                &Declared::of(
                    node,
                    None,
                    place,
                    Some(Element {
                        declared: target::bit("CONSTRUCTOR"),
                        typed: true,
                    }),
                ),
                None,
            );
        }
        "instanceof_expression" => pattern(context, node),
        "enum_constant" => {
            let name = node.child_by_field_name("name");
            let end = name.map_or(node.end_byte(), |name| name.start_byte());
            let element = Element {
                declared: target::bit("FIELD"),
                typed: true,
            };
            let place = (end, node.start_byte());
            handle(
                context,
                &Declared::of(node, name.map(|name| context.text(name)), place, Some(element)),
                None,
            );
        }
        _ if VARIABLES.contains(&kind) => variable(context, node),
        _ => {}
    }
}

fn parameters_of(list: Node) -> Vec<Node> {
    children(list)
        .into_iter()
        .filter(|part| {
            matches!(
                part.kind(),
                "formal_parameter" | "spread_parameter" | "receiver_parameter"
            )
        })
        .collect()
}

fn first_member(body: Node) -> Option<usize> {
    let mut members = children(body)
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"));
    let first = members.next()?;
    if first.kind() == "enum_body_declarations" {
        return children(first)
            .into_iter()
            .find(|part| part.is_named() && !part.kind().ends_with("comment"))
            .map(|member| member.start_byte());
    }
    Some(first.start_byte())
}

fn variable(context: &Context, node: Node) {
    let kind = node.kind();
    let owner = parent(node).map_or_default(|owner| owner.kind());
    let declared = match kind {
        "field_declaration" | "constant_declaration" => "FIELD",
        "local_variable_declaration" | "resource" | "enhanced_for_statement" => "LOCAL_VARIABLE",
        "formal_parameter"
            if owner == "formal_parameters"
                && parent(node)
                    .and_then(parent)
                    .is_some_and(|holder| holder.kind() == "record_declaration") =>
        {
            return;
        }
        _ => "PARAMETER",
    };
    let Some(written) = node.child_by_field_name("type").or_else(|| {
        children(node)
            .into_iter()
            .find(|part| part.kind().ends_with("type") || part.kind() == "type_identifier")
    }) else {
        return;
    };
    let var = context.text(written) == "var";
    let lombok_val = (declared == "LOCAL_VARIABLE"
        && context.resolver.index.lombok
        && context.resolver.lombok_name(context.text(written), "val"))
    .then_some(written);
    let modifiers = crate::java::helpers::modifiers(node);
    let end = if var {
        modifiers.map_or(node.start_byte(), |held| held.end_byte())
    } else {
        written.start_byte()
    };
    let element = Element {
        declared: target::bit(declared),
        typed: !var,
    };
    let names: Vec<Node> = match kind {
        "field_declaration" | "constant_declaration" | "local_variable_declaration" => {
            crate::java::helpers::declarators(node)
                .into_iter()
                .filter_map(|declarator| declarator.child_by_field_name("name"))
                .collect()
        }
        "spread_parameter" => children(node)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
            .and_then(|declarator| declarator.child_by_field_name("name"))
            .into_iter()
            .collect(),
        _ => node.child_by_field_name("name").into_iter().collect(),
    };
    for name in names {
        let place = (end, name.start_byte());
        let declared = Declared {
            reported: name,
            ..Declared::of(node, Some(context.text(name)), place, Some(element))
        };
        handle(context, &declared, lombok_val);
    }
}

/// `lombok_val` is the type of a local Lombok's `val` declares: Lombok puts a `@val` annotation there, after the
/// modifiers, so Error Prone sees one more declaration annotation, written as the type was.
fn handle(context: &Context, declared: &Declared, lombok_val: Option<Node>) {
    // A method's annotations written after its type parameters are children of the declaration, not of its modifiers.
    let mut annotations = crate::java::helpers::modifiers(declared.node).map_or_default(annotations_in);
    annotations.extend(annotations_in(declared.node));
    annotations.extend(lombok_val);
    check(context, declared, &annotations);
}

/// The type of a Lombok `val` local, standing for the `@val` annotation Lombok adds.
fn is_val(node: Node) -> bool {
    !matches!(node.kind(), "marker_annotation" | "annotation")
}

fn annotations_in(holder: Node) -> Vec<Node> {
    children(holder)
        .into_iter()
        .filter(|part| matches!(part.tag(), "marker_annotation" | "annotation"))
        .collect()
}

/// A pattern variable: `o instanceof final @A Type name`.
fn pattern(context: &Context, node: Node) {
    let (Some(written), Some(name)) = (node.child_by_field_name("right"), node.child_by_field_name("name")) else {
        return;
    };
    if written.kind() != "annotated_type" {
        return;
    }
    let annotations = annotations_in(written);
    let Some(inner) = children(written)
        .into_iter()
        .rfind(|part| part.is_named() && !annotations.contains(part))
    else {
        return;
    };
    let start = children(node)
        .into_iter()
        .find(|part| part.kind() == "final")
        .map_or(written.start_byte(), |keyword| keyword.start_byte());
    let element = Element {
        declared: target::bit("LOCAL_VARIABLE"),
        typed: true,
    };
    let place = (inner.start_byte(), name.start_byte());
    let declared = Declared {
        reported: name,
        start,
        ..Declared::of(node, Some(context.text(name)), place, Some(element))
    };
    check(context, &declared, &annotations);
}
