//! SunApi: a name that stands for a package of the `jdk.unsupported` module, a class in one, or a member of such a
//! class, outside imports. javac gives a name the symbol of what it stands for: a package, a class, or a field or
//! method, whose package is the package of its class.
use super::Context;
use super::lookup::field_of;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, children, named_children, parent};
use crate::java::types::model::Type;
use crate::java::types::project::jdk_major;
use tree_sitter::Node;

/// The packages of the `jdk.unsupported` module (the same on JDK 21 to 27).
const PACKAGES: &[&str] = &["com.sun.nio.file", "sun.misc", "sun.reflect"];

enum Named {
    Package(String),
    Class(String),
    Member(String, String),
}

fn package_of(context: &Context, class: &str) -> String {
    context
        .resolver
        .index
        .get(class)
        .map(|info| info.package.clone())
        .unwrap_or_default()
}

fn unsupported(context: &Context, named: &Named) -> Option<String> {
    let (package, shown) = match named {
        Named::Package(name) => (name.clone(), name.clone()),
        Named::Class(class) => (package_of(context, class), class.clone()),
        Named::Member(owner, name) => (package_of(context, owner), name.clone()),
    };
    PACKAGES.contains(&package.as_str()).then_some(shown)
}

/// What a simple name stands for.
fn simple(context: &Context, node: Node) -> Option<Named> {
    let text = context.text(node);
    if node.kind() == "identifier" && context.resolver.is_variable(node, text) {
        return field_of(context, node).map(|(owner, field)| Named::Member(owner.name.clone(), field.name.clone()));
    }
    match context
        .resolver
        .class_name(node, text)
        .filter(|name| context.resolver.index.has(name))
    {
        Some(class) => Some(Named::Class(class)),
        None => Some(Named::Package(text.to_string())),
    }
}

/// What a name or a dotted chain stands for.
fn named(context: &Context, node: Node) -> Option<Named> {
    match node.kind() {
        "identifier" | "type_identifier" => simple(context, node),
        "field_access" | "scoped_type_identifier" | "scoped_identifier" => {
            let inner = node.named_child(0)?;
            let last = node
                .child_by_field_name("field")
                .or_else(|| node.child_by_field_name("name"))
                .or_else(|| {
                    children(node)
                        .into_iter()
                        .rev()
                        .find(|part| part.kind() == "type_identifier")
                })?;
            let name = context.text(last);
            match named(context, inner) {
                Some(Named::Package(package)) => {
                    let joined = format!("{package}.{name}");
                    Some(if context.resolver.index.has(&joined) {
                        Named::Class(joined)
                    } else {
                        Named::Package(joined)
                    })
                }
                Some(Named::Class(class)) => {
                    let nested = format!("{class}.{name}");
                    Some(if context.resolver.index.has(&nested) {
                        Named::Class(nested)
                    } else {
                        Named::Member(class, name.to_string())
                    })
                }
                _ => {
                    field_of(context, node).map(|(owner, field)| Named::Member(owner.name.clone(), field.name.clone()))
                }
            }
        }
        _ => None,
    }
}

/// The `.` before the last name of a dotted node.
fn dot(node: Node) -> usize {
    children(node)
        .into_iter()
        .rev()
        .find(|part| part.kind() == ".")
        .map_or(node.start_byte(), |part| part.start_byte())
}

fn in_import(node: Node) -> bool {
    ancestor(node, &["import_declaration", "package_declaration"]).is_some()
}
/// Whether the node is a part of a larger name, which javac does not see as a tree of its own.
fn part_of_name(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "field_access" => holder.child_by_field_name("field") == Some(node),
        "scoped_type_identifier" | "scoped_identifier" => holder.named_child(0) != Some(node),
        "method_invocation" => holder.child_by_field_name("name") == Some(node),
        _ => {
            holder.child_by_field_name("name") == Some(node)
                && !matches!(holder.kind(), "marker_annotation" | "annotation")
        }
    }
}

fn report(context: &Context, matched: Node, offset: usize, named: Option<Named>) {
    if let Some(shown) = named.and_then(|named| unsupported(context, &named)) {
        let message = format!("{shown} is an internal JDK API which may be removed in a future release");
        context.report("SunApi", matched, offset, &message);
    }
}

pub fn sun_api(context: &Context, node: Node) {
    match node.tag() {
        "identifier" | "type_identifier" | "field_access" | "scoped_type_identifier" | "scoped_identifier" => {
            if part_of_name(node) || in_import(node) || context.text(node) == "var" {
                return;
            }
            let offset = if matches!(node.kind(), "identifier" | "type_identifier") {
                node.start_byte()
            } else {
                dot(node)
            };
            report(context, node, offset, named(context, node));
        }
        "method_invocation" => {
            let Some(name) = node.child_by_field_name("name") else {
                return;
            };
            let Some(call) = context.resolver.resolve_call(node) else {
                return;
            };
            let offset = if node.child_by_field_name("object").is_some() {
                dot_before(node, name)
            } else {
                name.start_byte()
            };
            report(
                context,
                node,
                offset,
                Some(Named::Member(call.declaring, context.text(name).to_string())),
            );
        }
        "lambda_expression" | "local_variable_declaration" | "enhanced_for_statement" | "resource" => {
            made_up_types(context, node)
        }
        "class_literal" => {
            let Some(kind) = node.named_child(0) else { return };
            let Some(Named::Class(class)) = named(context, kind) else {
                return;
            };
            report(
                context,
                node,
                dot(node),
                Some(Named::Member(class, "class".to_string())),
            );
        }
        _ => {}
    }
}

fn dot_before(call: Node, name: Node) -> usize {
    children(call)
        .into_iter()
        .filter(|part| part.kind() == "." && part.end_byte() <= name.start_byte())
        .last()
        .map_or(name.start_byte(), |part| part.start_byte())
}

/// The first JDK whose javac gives the type trees it makes up for `var` and for lambda parameters without a type the
/// position of the variable; before it they have none.
const PLACED_FROM: u32 = 25;

/// The packages and classes of the type tree javac makes up for a variable declared without a type: `var`, or a lambda
/// parameter without one. Error Prone sees that tree like a written one.
fn written_var<'t>(context: &Context, holder: Node<'t>) -> Option<Node<'t>> {
    holder
        .child_by_field_name("type")
        .filter(|kind| context.text(*kind) == "var")
}

fn made_up_types(context: &Context, node: Node) {
    let written = |holder| written_var(context, holder);
    let mut found: Vec<(Node, Option<Type>)> = Vec::new();
    match node.kind() {
        "lambda_expression" => {
            let Some(parameters) = node.child_by_field_name("parameters") else {
                return;
            };
            if parameters.kind() == "identifier" {
                found.push((parameters, context.resolver.inferred_parameter(node, 0)));
            }
            let listed = named_children(parameters)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"));
            for (position, parameter) in listed.enumerate() {
                let at = if parameter.kind() == "identifier" {
                    Some(parameter)
                } else {
                    written(parameter)
                };
                if let Some(at) = at {
                    found.push((at, context.resolver.inferred_parameter(node, position)));
                }
            }
        }
        "enhanced_for_statement" => {
            let (Some(at), Some(name), Some(body)) = (
                written(node),
                node.child_by_field_name("name"),
                node.child_by_field_name("body"),
            ) else {
                return;
            };
            found.push((at, local_type(context.resolver.binding(body, context.text(name)))));
        }
        _ => {
            let Some(at) = written(node) else { return };
            let declarators: Vec<Node> = if node.kind() == "resource" {
                vec![node]
            } else {
                crate::java::helpers::declarators(node)
            };
            for declarator in declarators {
                found.push((
                    at,
                    declarator
                        .child_by_field_name("value")
                        .and_then(|value| context.resolver.type_of(value)),
                ));
            }
        }
    }
    for (at, kind) in found {
        let mut named = Vec::new();
        if let Some(kind) = kind {
            parts(context, &kind, &mut named);
        }
        for shown in named
            .iter()
            .filter(|(_, package)| PACKAGES.contains(&package.as_str()))
            .map(|(shown, _)| shown)
        {
            let message = format!("{shown} is an internal JDK API which may be removed in a future release");
            if jdk_major() >= PLACED_FROM {
                context.report("SunApi", at, at.start_byte(), &message);
            } else if !context.suppressed("SunApi", at) {
                context.report_unplaced("SunApi", &message);
            }
        }
    }
}

fn local_type(binding: Option<crate::java::types::expr::Binding>) -> Option<Type> {
    match binding {
        Some(crate::java::types::expr::Binding::Local(kind)) => kind,
        _ => None,
    }
}

/// The names of javac's made-up type tree, each with the package whose module decides: each class with the classes
/// and packages that qualify it, and the same for its type arguments, array elements and wildcard bounds. javac
/// qualifies a class with the owners of its symbol, so the packages above a class's package belong to the class's
/// module there.
fn parts(context: &Context, kind: &Type, named: &mut Vec<(String, String)>) {
    match kind {
        Type::Class(name, arguments) => {
            let package = package_of(context, name);
            let pieces: Vec<&str> = name.split('.').collect();
            for count in (1..=pieces.len()).rev() {
                let prefix = pieces[..count].join(".");
                let owner = if context.resolver.index.has(&prefix) {
                    package_of(context, &prefix)
                } else {
                    package.clone()
                };
                named.push((prefix, owner));
            }
            for argument in arguments {
                parts(context, argument, named);
            }
        }
        Type::Array(element) | Type::Bounded(_, element) => parts(context, element, named),
        _ => {}
    }
}
