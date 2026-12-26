//! UnnecessaryStringBuilder: a StringBuilder that only concatenates.
use super::Context;
use super::fixes::Fix;
use super::shape::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, children, parent, walk};
use crate::java::types::model::Type;
use tree_sitter::Node;

const MESSAGE: &str = "Prefer string concatenation over explicitly using `StringBuilder#append`, since `+` reads better and has equivalent or better performance.";

fn exact_builder(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Class(name, _)) if name == "java.lang.StringBuilder")
}

fn folded(node: Node) -> bool {
    match node.kind() {
        "string_literal" => true,
        "binary_expression" => {
            node.child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "+")
                && node.child_by_field_name("left").is_some_and(folded)
                && node.child_by_field_name("right").is_some_and(folded)
        }
        _ => false,
    }
}

pub(super) fn requires_parentheses(node: Node) -> bool {
    match node.kind() {
        "identifier"
        | "field_access"
        | "method_invocation"
        | "array_access"
        | "parenthesized_expression"
        | "object_creation_expression"
        | "method_reference"
        | "this" => false,
        "lambda_expression" => parent(node).is_some_and(|holder| holder.kind() == "lambda_expression"),
        "string_literal" => false,
        "binary_expression" if folded(node) => true,
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal"
        | "decimal_floating_point_literal"
        | "hex_floating_point_literal"
        | "character_literal"
        | "true"
        | "false"
        | "null_literal" => false,
        "unary_expression" | "update_expression" => {
            let holder = parent(node);
            let sign = node
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(operator.kind(), "+" | "-"));
            if holder.is_some_and(|holder| {
                holder.kind() == "cast_expression"
                    && holder.child_by_field_name("type").is_some_and(|kind| {
                        !matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type")
                    })
            }) && sign
            {
                return true;
            }
            holder.is_some_and(|holder| {
                matches!(holder.kind(), "field_access" | "method_invocation")
                    && holder.child_by_field_name("object") == Some(node)
            })
        }
        _ => true,
    }
}

fn replacement(context: &Context, list: &[Node]) -> String {
    if list.is_empty() {
        return "\"\"".to_string();
    }
    let shown: Vec<String> = list
        .iter()
        .map(|part| {
            if requires_parentheses(*part) {
                format!("({})", context.text(*part))
            } else {
                context.text(*part).to_string()
            }
        })
        .collect();
    shown.join(" + ")
}

fn appendable(context: &Context, kind: &Type) -> bool {
    matches!(kind, Type::Class(name, _) if context.resolver.index.is_subtype(name, "java.lang.Appendable"))
}

/// The type the place of the builder asks for; `None` where Error Prone has no target.
fn target<'t>(context: &Context, current: Node<'t>) -> Option<(Type, Option<Node<'t>>)> {
    let mut inner = current;
    let mut holder = parent(current)?;
    while holder.kind() == "parenthesized_expression" {
        inner = holder;
        holder = parent(holder)?;
    }
    if holder.kind() == "variable_declarator" && holder.child_by_field_name("value") == Some(inner) {
        let declaration = parent(holder)?;
        let written = declaration.child_by_field_name("type")?;
        if context.text(written) == "var" {
            return Some((Type::class("java.lang.StringBuilder"), Some(holder)));
        }
        return Some((context.resolver.type_node(written)?, Some(holder)));
    }
    if holder.kind() == "expression_statement" {
        return None;
    }
    if holder.kind() == "lambda_expression" && holder.child_by_field_name("body") == Some(inner) {
        return context.resolver.returned_type(current).map(|kind| (kind, None));
    }
    if holder.kind() == "method_invocation" && holder.child_by_field_name("object") == Some(inner) {
        let method = holder
            .child_by_field_name("name")
            .map_or_default(|name| context.text(name));
        let plain = matches!(
            method,
            "toString"
                | "hashCode"
                | "equals"
                | "getClass"
                | "length"
                | "charAt"
                | "isEmpty"
                | "subSequence"
                | "chars"
                | "codePoints"
        );
        return Some((
            Type::class(if plain {
                "java.lang.Object"
            } else {
                "java.lang.StringBuilder"
            }),
            None,
        ));
    }
    if holder.kind() == "cast_expression" && holder.child_by_field_name("value") == Some(inner) {
        return context
            .resolver
            .type_node(holder.child_by_field_name("type")?)
            .map(|kind| (kind, None));
    }
    if holder.kind() == "argument_list" {
        let call = parent(holder)?;
        let position = arguments(call).iter().position(|argument| *argument == inner)?;
        let (_, formals) = context.resolver.call_formals(call)?;
        return formals.get(position).cloned().map(|kind| (kind, None));
    }
    context.resolver.expected(inner).map(|kind| (kind, None))
}

fn rewritable(context: &Context, declarator: Node) -> bool {
    let is_alone = parent(declarator).is_some_and(|declaration| {
        let parts = children(declaration).into_iter();
        declaration.kind() == "local_variable_declaration"
            && parts.filter(|part| part.kind() == "variable_declarator").count() == 1
    });
    if !is_alone {
        return false;
    }
    let Some(name) = declarator.child_by_field_name("name") else {
        return false;
    };
    let text = context.text(name);
    let Some(scope) = ancestor(
        declarator,
        &[
            "method_declaration",
            "constructor_declaration",
            "lambda_expression",
            "static_initializer",
            "class_body",
        ],
    ) else {
        return false;
    };
    let mut ok = true;
    walk(scope, |node| {
        let is_usage = ok && node.kind() == "identifier" && context.text(node) == text && node.id() != name.id();
        ok = ok && (!is_usage || works_on_string(context, node, text));
    });
    ok
}

/// The methods a `String` has as well.
const SHARED: [&str; 10] = [
    "toString",
    "hashCode",
    "equals",
    "getClass",
    "length",
    "charAt",
    "isEmpty",
    "subSequence",
    "chars",
    "codePoints",
];

/// Whether a place with the variable's name still compiles when the variable is a `String`.
fn works_on_string(context: &Context, node: Node, text: &str) -> bool {
    let holder = parent(node);
    let is_bound =
        holder.is_some_and(|holder| holder.kind() == "method_reference" && holder.named_child(0) == Some(node));
    if is_bound && context.resolver.is_variable(node, text) {
        return false;
    }
    if !super::values::value_name(node) || !context.resolver.is_variable(node, text) {
        return true;
    }
    let is_called =
        |holder: &Node| holder.kind() == "method_invocation" && holder.child_by_field_name("object") == Some(node);
    if let Some(call) = holder.filter(is_called) {
        let method = call.child_by_field_name("name");
        return SHARED.contains(&method.map_or_default(|name| context.text(name)));
    }
    target(context, node).is_some_and(|(kind, _)| !appendable(context, &kind))
}

pub fn unnecessary_string_builder(context: &Context, node: Node) {
    if node.tag() != "object_creation_expression" || children(node).iter().any(|part| part.tag() == "class_body") {
        return;
    }
    let is_builder = node
        .child_by_field_name("type")
        .is_some_and(|kind| context.text(kind).ends_with("StringBuilder"));
    if !is_builder || !exact_builder(context, node) {
        return;
    }
    let Some(chain) = Chain::of(context, node) else { return };
    let text = replacement(context, &chain.parts);
    let end = chain.end;
    let replaced = |text: String| Fix::replace(end.start_byte(), end.end_byte(), text);
    if chain.is_string {
        let is_receiver = parent(end).is_some_and(|holder| {
            matches!(holder.kind(), "field_access" | "method_invocation")
                && holder.child_by_field_name("object") == Some(end)
        });
        let text = if is_receiver { format!("({text})") } else { text };
        return report(context, end, preferred(end), replaced(text));
    }
    let Some((kind, variable)) = target(context, end) else {
        return;
    };
    if !appendable(context, &kind) {
        return report(context, end, preferred(end), replaced(text));
    }
    let Some(declarator) = variable.filter(|declarator| rewritable(context, *declarator)) else {
        return;
    };
    if let Some(fix) = declared_as_string(context, declarator, text) {
        let name = declarator.child_by_field_name("name").unwrap_or(declarator);
        report(context, declarator, name.start_byte(), fix);
    }
}

fn report(context: &Context, node: Node, at: usize, fix: Fix) {
    context.report_fixed("UnnecessaryStringBuilder", node, at, MESSAGE, &[fix]);
}

fn declared_as_string(context: &Context, declarator: Node, text: String) -> Option<Fix> {
    let written = parent(declarator)?.child_by_field_name("type")?;
    let value = declarator.child_by_field_name("value")?;
    let fix = if context.text(written) == "var" {
        Fix::new()
    } else {
        Fix::replace(written.start_byte(), written.end_byte(), "String")
    };
    Some(fix.and(value.start_byte(), value.end_byte(), text))
}

/// The calls on a new builder: what they append, up to `toString()` or the last `append`.
struct Chain<'t> {
    parts: Vec<Node<'t>>,
    end: Node<'t>,
    is_string: bool,
}

impl<'t> Chain<'t> {
    /// `None` when the builder is given or asked anything else.
    fn of(context: &Context, creation: Node<'t>) -> Option<Self> {
        let is_text = |argument: &Node| {
            matches!(
                context.resolver.type_of(*argument),
                Some(Type::Class(name, _)) if context.resolver.index.is_subtype(&name, "java.lang.CharSequence")
            )
        };
        let mut parts = arguments(creation);
        if parts.len() > 1 {
            return None;
        }
        parts.retain(is_text);
        let mut end = creation;
        while let Some(call) = parent(end)
            .filter(|call| call.kind() == "method_invocation" && call.child_by_field_name("object") == Some(end))
        {
            if !exact_builder(context, end) {
                return None;
            }
            let name = call.child_by_field_name("name");
            end = call;
            match name.map_or_default(|name| context.text(name)) {
                "append" => match arguments(call)[..] {
                    [only] => parts.push(only),
                    _ => return None,
                },
                "toString" => {
                    return Some(Self {
                        parts,
                        end,
                        is_string: true,
                    });
                }
                _ => return None,
            }
        }
        Some(Self {
            parts,
            end,
            is_string: false,
        })
    }
}
