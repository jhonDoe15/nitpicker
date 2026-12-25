//! FormatStringAnnotation, with `StrictFormatStringValidation`: what may be passed as the `@FormatString` argument.
use super::Context;
use super::call_match::static_on_class;
use super::consts::{Const, constant};
use super::finals::{considered_final, local_of};
use super::format_checks::annotated_arguments;
use super::format_validation::{constant_strings, validate};
use super::hierarchy::declared_method;
use super::javac_print::printed;
use super::positions::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::nodes::sitter::ancestor_until;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::Binding;
use crate::java::types::model::{Method, Type};
use tree_sitter::Node;

const FORMAT_METHOD: &str = "com.google.errorprone.annotations.FormatMethod";
const FORMAT_STRING: &str = "com.google.errorprone.annotations.FormatString";
const CHECK: &str = "FormatStringAnnotation";

fn string() -> Type {
    Type::class("java.lang.String")
}

fn marked(names: Option<&Vec<String>>) -> bool {
    names.is_some_and(|names| names.iter().any(|name| name == FORMAT_STRING))
}

fn is_format_method(method: &Method) -> bool {
    method.detail.annotations.iter().any(|name| name == FORMAT_METHOD)
}

/// `isFormatStringParameter`: a `String` parameter of a `@FormatMethod` that is marked, or is its first `String`
/// parameter with no marked one after it.
fn is_format_string_parameter(method: &Method, at: usize) -> bool {
    if method.parameters.get(at) != Some(&string()) || !is_format_method(method) {
        return false;
    }
    if marked(method.detail.parameter_annotations.get(at)) {
        return true;
    }
    for (other, parameter) in method.parameters.iter().enumerate() {
        if *parameter == string()
            && (other < at || (other > at && marked(method.detail.parameter_annotations.get(other))))
        {
            return false;
        }
    }
    true
}

fn shown_types(types: &[Type]) -> String {
    format!(
        "[{}]",
        types
            .iter()
            .map(super::compat::qualified)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn parameter_rule(context: &Context, format: Node, name: Node, arguments: &[Node]) -> Option<String> {
    let invalid = || {
        Some(format!(
            "Format strings must be compile time constants or parameters annotated @FormatString: {}",
            printed(context.file, format)
        ))
    };
    let Some(method) = ancestor_until(
        name,
        &["method_declaration", "constructor_declaration"],
        &["lambda_expression", "class_body"],
    ) else {
        return invalid();
    };
    let Some((_, declared)) = declared_method(context, method) else {
        return None;
    };
    let position = super::hierarchy::formals(method).iter().position(|formal| {
        formal
            .child_by_field_name("name")
            .is_some_and(|written| written.id() == name.id())
    })?;
    if !is_format_string_parameter(declared, position) {
        return invalid();
    }
    let expected: Vec<Type> = declared.generic_parameters[position + 1..].to_vec();
    let passed: Vec<Type> = arguments
        .iter()
        .map(|argument| context.resolver.type_of(*argument).map(|found| found.erased()))
        .collect::<Option<_>>()?;
    if expected.len() != passed.len() {
        return Some(format!(
            "The number of format arguments passed with an @FormatString must match the number of format arguments in the @FormatMethod header where the format string was declared.\n\tFormat args passed: {}\n\tFormat args expected: {}",
            passed.len(),
            expected.len()
        ));
    }
    let erase = |declared: &Type| match declared {
        Type::Variable(variable) => super::array_calls::variable_bound(context, name, variable)
            .map_or_else(|| Type::class("java.lang.Object"), |bound| bound.erased()),
        other => other.erased(),
    };
    if expected
        .iter()
        .zip(&passed)
        .any(|(declared, found)| erase(declared) != *found)
    {
        return Some(format!(
            "The format argument types passed with an @FormatString must match the types of the format arguments in the @FormatMethod header where the format string was declared.\n\tFormat arg types passed: {}\n\tFormat arg types expected: {}",
            shown_types(&passed),
            shown_types(&expected)
        ));
    }
    None
}

/// The type of a declaration as javac prints it: as written, or the inferred type in full for `var`.
fn written_type(context: &Context, declaration: Node, name: Option<Node>) -> String {
    let written = declaration
        .child_by_field_name("type")
        .map(|kind| context.text(kind))
        .unwrap_or_default();
    if written != "var" {
        return written.to_string();
    }
    let declarator = name
        .and_then(parent)
        .filter(|above| above.kind() == "variable_declarator");
    let value = declarator.and_then(|above| above.child_by_field_name("value"));
    value
        .or(name)
        .and_then(|node| context.resolver.type_of(node))
        .map(|found| super::compat::qualified(&found))
        .unwrap_or_else(|| written.to_string())
}

/// An annotation as javac prints it: a lone unnamed argument is the element `value`.
fn annotation_text(context: &Context, annotation: Node) -> String {
    let arguments = annotation
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default();
    let (Some(name), [only]) = (annotation.child_by_field_name("name"), arguments.as_slice()) else {
        return super::javac_print::annotation_printed(context.file, annotation);
    };
    if only.kind() == "element_value_pair" {
        return super::javac_print::annotation_printed(context.file, annotation);
    }
    format!("@{}(value = {})", context.text(name), printed(context.file, *only))
}

/// A declaration as javac prints it: each annotation on a line of its own, then the flags, the type and the name.
fn declaration_text(context: &Context, declaration: Node, declarator: Node) -> String {
    let parts = crate::java::helpers::modifiers(declaration)
        .map(children)
        .unwrap_or_default();
    let annotations: String = parts
        .iter()
        .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
        .map(|part| format!("{}\n", annotation_text(context, *part)))
        .collect();
    let modifiers: Vec<&str> = parts
        .iter()
        .filter(|part| !part.is_named())
        .map(|part| context.text(*part))
        .collect();
    let written = written_type(context, declaration, declarator.child_by_field_name("name"));
    let name = declarator
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    let mut text = annotations;
    text.extend(modifiers.iter().map(|keyword| format!("{keyword} ")));
    text.push_str(&format!("{written} {name}"));
    if let Some(value) = declarator.child_by_field_name("value") {
        text.push_str(&format!(" = {}", printed(context.file, value)));
    }
    text
}

fn local_rule(context: &Context, format: Node, declaration: Node, name: &str, arguments: &[Node]) -> Option<String> {
    let declarator = named_children(declaration).into_iter().find(|part| {
        part.kind() == "variable_declarator"
            && part
                .child_by_field_name("name")
                .is_some_and(|written| context.text(written) == name)
    })?;
    let Some(value) = declarator.child_by_field_name("value") else {
        return Some(format!(
            "Variables used as format strings must be initialized when they are declared.\nInvalid declaration: {}",
            declaration_text(context, declaration, declarator)
        ));
    };
    if !matches!(constant(context, value), Some(Const::Str(_))) {
        return Some(format!(
            "Local format string variables must only be assigned to compile time constant values. Invalid format string assignment: {}",
            declaration_text(context, declaration, declarator)
        ));
    }
    let _ = format;
    validate(
        context,
        None,
        &std::iter::once(value)
            .chain(arguments.iter().copied())
            .collect::<Vec<_>>(),
    )
}

/// `StrictFormatStringValidation.validate`.
fn strict(context: &Context, format: Node, arguments: &[Node]) -> Option<String> {
    let mockito = ["org.mockito.Matchers", "org.mockito.ArgumentMatchers"]
        .iter()
        .any(|owner| {
            format.kind() == "method_invocation"
                && format
                    .child_by_field_name("name")
                    .is_some_and(|name| static_on_class(context, format, owner, &[context.text(name)]))
        });
    if mockito {
        return None;
    }
    if !constant_strings(context, format).is_empty() {
        return validate(
            context,
            None,
            &std::iter::once(format)
                .chain(arguments.iter().copied())
                .collect::<Vec<_>>(),
        );
    }
    let shown = printed(context.file, format);
    if let Some(message) = declared_by_javac_as_other(context, format, &shown) {
        return message;
    }
    let name = match format.kind() {
        "identifier" => context.text(format),
        "field_access" => format
            .child_by_field_name("field")
            .map(|field| context.text(field))
            .unwrap_or_default(),
        _ => "",
    };
    let binding = (!name.is_empty())
        .then(|| context.resolver.binding(format, name))
        .flatten();
    let Some(binding) = binding.or_else(|| {
        (format.kind() == "field_access")
            .then(|| context.resolver.binding(format, name))
            .flatten()
    }) else {
        return Some(format!(
            "Format strings must be either literals or variables. Other expressions are not valid.\nInvalid format string: {shown}"
        ));
    };
    let is_captured = format.kind() == "identifier"
        && matches!(binding, Binding::Local(_))
        && local_of(context, format, name).is_none();
    if !is_captured
        && !considered_final(
            context,
            if format.kind() == "field_access" {
                format.child_by_field_name("field")?
            } else {
                format
            },
        )
    {
        return Some("All variables passed as @FormatString must be final or effectively final".to_string());
    }
    let not_local = || {
        Some(format!(
            "Variables used as format strings that are not local variables must be compile time constants.\n{shown} is neither a local variable nor a compile time constant."
        ))
    };
    if matches!(binding, Binding::Field(..)) || format.kind() != "identifier" {
        return not_local();
    }
    let Some(local) = local_of(context, format, name).or_else(|| captured(context, format, name)) else {
        return None;
    };
    let holder = parent(local.name)?;
    match holder.kind() {
        "formal_parameter" | "spread_parameter" => parameter_rule(context, format, local.name, arguments),
        "variable_declarator" if local.declaration.kind() == "local_variable_declaration" => {
            local_rule(context, format, local.declaration, name, arguments)
        }

        "inferred_parameters" | "lambda_expression" => Some(format!(
            "Format strings must be compile time constants or parameters annotated @FormatString: {shown}"
        )),
        _ if local.declaration.kind() == "enhanced_for_statement" => {
            let written = written_type(context, local.declaration, Some(local.name));
            let modifier = if crate::java::helpers::has_modifier(local.declaration, "final") {
                "final "
            } else {
                ""
            };
            Some(format!(
                "Variables used as format strings must be initialized when they are declared.\nInvalid declaration: {modifier}{written} {name}"
            ))
        }
        _ => not_local(),
    }
}

/// Pattern bindings are not locals to javac and record components are fields (or, in a compact constructor,
/// parameters); the binding lookup here knows neither, so they get their own answer. `Some(None)` is a format
/// string that is fine, `None` leaves the usual rules to decide.
fn declared_by_javac_as_other(context: &Context, format: Node, shown: &str) -> Option<Option<String>> {
    let not_local = || {
        Some(Some(format!(
            "Variables used as format strings that are not local variables must be compile time constants.\n{shown} is neither a local variable nor a compile time constant."
        )))
    };
    let not_final = || {
        Some(Some(
            "All variables passed as @FormatString must be final or effectively final".to_string(),
        ))
    };
    if format.kind() == "field_access" {
        let this = format
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "this");
        let name = context.text(format.child_by_field_name("field")?);
        return if this && record_component(context, format, name).is_some() {
            not_local()
        } else {
            None
        };
    }
    if format.kind() != "identifier" {
        return None;
    }
    let name = context.text(format);
    if local_of(context, format, name).is_some() || captured(context, format, name).is_some() {
        return None;
    }
    if let Some((pattern, scope)) = pattern_binding(context, format, name) {
        let is_final = children(pattern)
            .iter()
            .any(|part| part.kind() == "modifiers" && context.text(*part).contains("final"));
        let (assigned, _) = super::finals::assignments(context, scope, name, pattern.start_byte());
        return if assigned > 0 && !is_final {
            not_final()
        } else {
            not_local()
        };
    }
    let (_, compact) = record_component(context, format, name)?;
    let Some(constructor) = compact else { return not_local() };
    let (assigned, _) = super::finals::assignments(context, constructor, name, constructor.start_byte());
    if assigned > 0 {
        return not_final();
    }
    Some(Some(format!(
        "Format strings must be compile time constants or parameters annotated @FormatString: {shown}"
    )))
}

/// The `instanceof` or type pattern that declares `name` before the usage, and the method, lambda or initializer
/// around it that the variable could be assigned in.
fn pattern_binding<'t>(context: &Context, usage: Node<'t>, name: &str) -> Option<(Node<'t>, Node<'t>)> {
    let mut scope = parent(usage);
    while let Some(at) = scope.filter(|at| {
        !matches!(
            at.kind(),
            "method_declaration"
                | "constructor_declaration"
                | "compact_constructor_declaration"
                | "class_body"
                | "lambda_expression"
        )
    }) {
        scope = parent(at);
    }
    let scope = scope?;
    let mut found = None;
    crate::engine::source::walk(scope, |node| {
        if found.is_some() || node.start_byte() >= usage.start_byte() {
            return;
        }
        let declared = match node.kind() {
            "instanceof_expression" => node.child_by_field_name("name"),
            "type_pattern" => named_children(node)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .last()
                .filter(|part| part.kind() == "identifier"),
            _ => None,
        };
        if declared.is_some_and(|declared| context.text(declared) == name) {
            found = Some(node);
        }
    });
    found.map(|pattern| (pattern, scope))
}

/// The record component `name` seen from a usage inside the record's own body, and the compact constructor the
/// usage is in, if any.
fn record_component<'t>(context: &Context, usage: Node<'t>, name: &str) -> Option<(Node<'t>, Option<Node<'t>>)> {
    let mut compact = None;
    let mut at = parent(usage);
    while let Some(node) = at {
        match node.kind() {
            "compact_constructor_declaration" => compact = Some(node),
            "class_body" => {
                let record = parent(node).filter(|holder| holder.kind() == "record_declaration")?;
                let components = record
                    .child_by_field_name("parameters")
                    .map(named_children)
                    .unwrap_or_default();
                let component = components.into_iter().find(|part| {
                    part.child_by_field_name("name")
                        .is_some_and(|written| context.text(written) == name)
                })?;
                return Some((component, compact));
            }
            _ => {}
        }
        at = parent(node);
    }
    None
}

/// A local of an enclosing method seen from inside a local or anonymous class: Java makes it effectively final.
fn captured<'t>(context: &Context, usage: Node<'t>, name: &str) -> Option<super::finals::Local<'t>> {
    let mut current = parent(usage);
    while let Some(at) = current {
        if at.kind() == "class_body" {
            let holder = parent(at)?;
            if let Some(found) = local_of(context, holder, name) {
                return Some(found);
            }
        }
        current = parent(at);
    }
    None
}

fn invocation(context: &Context, node: Node, method: &Method) {
    let formatted = annotated_arguments(context, method, &arguments(node));
    let Some((format, rest)) = formatted.split_first() else {
        return;
    };
    if let Some(message) = strict(context, *format, rest) {
        let at = match node.kind() {
            "explicit_constructor_invocation" | "enum_constant" => node
                .child_by_field_name("arguments")
                .map_or(node.start_byte(), |list| list.start_byte()),
            _ => preferred(context, node),
        };
        context.report(CHECK, node, at, &message);
    }
}

fn declaration(context: &Context, node: Node) {
    let Some((_, method)) = declared_method(context, node) else {
        return;
    };
    let format_method = is_format_method(method);
    let formals = super::hierarchy::formals(node);
    let (mut found_format, mut found_string) = (false, false);
    for (at, formal) in formals.iter().enumerate() {
        let is_string = method.parameters.get(at) == Some(&string()) && formal.kind() != "spread_parameter";
        found_string |= is_string;
        if !marked(method.detail.parameter_annotations.get(at)) {
            continue;
        }
        let name = preferred_name(*formal);
        if !format_method {
            let message = format!(
                "A parameter can only be annotated @FormatString in a method annotated @FormatMethod: {}",
                context.text(*formal)
            );
            context.report(CHECK, node, preferred_name(node), &message);
            return;
        }
        if !is_string {
            context.report(CHECK, *formal, name, "Only strings can be annotated @FormatString.");
            return;
        }
        if found_format {
            context.report(
                CHECK,
                node,
                preferred_name(node),
                "A method cannot have more than one @FormatString parameter.",
            );
            return;
        }
        found_format = true;
    }
    if format_method && !found_string {
        context.report(
            CHECK,
            node,
            preferred_name(node),
            "An @FormatMethod must contain at least one String parameter.",
        );
    }
}

fn preferred_name(node: Node) -> usize {
    let name = node.child_by_field_name("name").or_else(|| {
        children(node)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
            .and_then(|part| part.child_by_field_name("name"))
    });
    name.map_or(node.start_byte(), |name| name.start_byte())
}

pub fn format_string_annotation(context: &Context, node: Node) {
    match node.tag() {
        "method_invocation" => {
            if let Some(resolved) = context.resolver.resolve_call(node) {
                invocation(context, node, &resolved.method);
            }
        }
        "object_creation_expression" if !children(node).iter().any(|part| part.kind() == "class_body") => {
            if let Some(resolved) = context.resolver.resolve_constructor(node) {
                invocation(context, node, &resolved.method);
            }
        }
        "explicit_constructor_invocation" => {
            if let Some(resolved) = context.resolver.resolve_delegation(node) {
                invocation(context, node, &resolved.method);
            }
        }
        "enum_constant" if node.child_by_field_name("arguments").is_some() => {
            if let Some((resolved, _)) = context.resolver.call_formals(node) {
                invocation(context, node, &resolved.method);
            }
        }
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
            declaration(context, node)
        }
        _ => {}
    }
}
