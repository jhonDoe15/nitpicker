//! Which classes FindSecBugs checks for XSS_SERVLET, from lab runs: only a class that declares a field, a parameter or
//! a local variable (a lambda's, a pattern's or a loop's too) of one of the servlet response types below. The types
//! are matched by name: a subclass or an array of them, a cast to them, a class literal, a method that only returns
//! one, an abstract method's parameter and a nested or anonymous class's variables do not count. Response splitting
//! checks every class. A `var` loop variable is not read (its element type is not worked out here).
use crate::engine::source::children;
use crate::java::helpers::declarators;
use crate::java::spotbugs::Context;
use crate::java::types::model::Type;
use tree_sitter::Node;

const RESPONSES: &[&str] = &[
    "javax.servlet.ServletResponse",
    "javax.servlet.ServletResponseWrapper",
    "javax.servlet.http.HttpServletResponse",
    "javax.servlet.http.HttpServletResponseWrapper",
    "jakarta.servlet.ServletResponse",
    "jakarta.servlet.ServletResponseWrapper",
    "jakarta.servlet.http.HttpServletResponse",
    "jakarta.servlet.http.HttpServletResponseWrapper",
];

const CLASS_BODIES: &[&str] = &["class_body", "interface_body", "enum_body", "annotation_type_body"];

const DECLARATIONS: &[&str] = &[
    "class_declaration",
    "record_declaration",
    "enum_declaration",
    "interface_declaration",
];

fn response(kind: Option<Type>) -> bool {
    kind.is_some_and(|kind| matches!(kind, Type::Class(..)) && RESPONSES.contains(&kind.erased().name().as_str()))
}

/// The type of a variable written with `var` is that of its value.
fn variable(context: &Context, holder: Node, declarator: Option<Node>) -> Option<Type> {
    let written = holder.child_by_field_name("type")?;
    if context.text(written) != "var" {
        return context.resolver.declared_type(holder, declarator);
    }
    if holder.kind() == "enhanced_for_statement" {
        return None;
    }
    declarator
        .or(Some(holder))
        .and_then(|node| node.child_by_field_name("value"))
        .and_then(|value| context.resolver.type_of(value))
}

fn declares_response(context: &Context, node: Node) -> bool {
    match node.kind() {
        "field_declaration" | "local_variable_declaration" => declarators(node)
            .into_iter()
            .any(|declarator| response(variable(context, node, Some(declarator)))),
        "formal_parameter" | "resource" | "enhanced_for_statement" => response(variable(context, node, None)),
        "instanceof_expression" if node.child_by_field_name("name").is_some() => response(
            node.child_by_field_name("right")
                .and_then(|kind| context.resolver.type_node(kind)),
        ),
        "type_pattern" => response(
            children(node)
                .into_iter()
                .find(|part| part.kind() != "identifier" && part.is_named())
                .and_then(|kind| context.resolver.type_node(kind)),
        ),
        "lambda_expression" => {
            let Some(parameters) = node.child_by_field_name("parameters") else {
                return false;
            };
            let names: Vec<Node> = match parameters.kind() {
                "identifier" => vec![parameters],
                "inferred_parameters" => children(parameters)
                    .into_iter()
                    .filter(|part| part.kind() == "identifier")
                    .collect(),
                _ => Vec::new(),
            };
            (0..names.len()).any(|position| response(context.resolver.inferred_parameter(node, position)))
        }
        _ => false,
    }
}

/// Whether a class (or a record's header, or an anonymous class) declares a variable of a servlet response type.
pub fn answers(context: &Context, class: Node) -> bool {
    let body = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"));
    let mut pending: Vec<Node> = class
        .child_by_field_name("parameters")
        .into_iter()
        .chain(body)
        .collect();
    while let Some(node) = pending.pop() {
        if declares_response(context, node) {
            return true;
        }
        if (CLASS_BODIES.contains(&node.kind()) && Some(node) != body)
            || (DECLARATIONS.contains(&node.kind()) && node != class)
        {
            continue;
        }
        if node.kind() == "method_declaration" && node.child_by_field_name("body").is_none() {
            continue;
        }
        pending.extend(children(node));
    }
    false
}

/// Whether the class is one a JSP compiles to, which alone FindSecBugs checks for XSS_JSP_PRINT.
pub fn page(context: &Context, own: &str) -> bool {
    context
        .resolver
        .index
        .superclasses(own)
        .iter()
        .any(|above| above == "org.apache.jasper.runtime.HttpJspBase")
}
