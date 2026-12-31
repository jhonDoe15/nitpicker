//! JACKSON_UNSAFE_DESERIALIZATION (UnsafeJacksonDeserializationDetector), measured on test code, priority 1:
//! - each call of `enableDefaultTyping` on Jackson's `ObjectMapper` or a subclass of it, outside `ObjectMapper` itself,
//!   once per line and called method;
//! - each field, the component of a record too, annotated with `@JsonTypeInfo` whose `use` is `Id.CLASS` or
//!   `Id.MINIMAL_CLASS`, on no line. The annotation on a class or method is not looked at.
//!
//! `activateDefaultTyping`, which takes a validator, is not reported.
use super::super::dumb::numbers::bits::file_line;
use super::super::dumb::numbers::source::called_place;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line as invoke_line;
use super::super::{Context, names, place};
use crate::engine::source::{children, named_children};
use crate::java::helpers::{class_body, declarators, simple_name};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "JACKSON_UNSAFE_DESERIALIZATION";
pub const MARKS: &[&str] = &["enableDefaultTyping", "JsonTypeInfo"];
const MAPPER: &str = "com.fasterxml.jackson.databind.ObjectMapper";
const TYPED: &str = "com.fasterxml.jackson.annotation.JsonTypeInfo";
const BY_CLASS: &[&str] = &["CLASS", "MINIMAL_CLASS"];

fn full(context: &Context, kind: &Type) -> String {
    match kind.erased() {
        Type::Array(element) => format!("{}[]", full(context, &element)),
        Type::Class(name, _) => names::binary(context, &name),
        other => other.name(),
    }
}

pub fn check(context: &Context, own: &str, method: &Compiled) {
    if !context.wants(&[PATTERN]) || own == MAPPER {
        return;
    }
    let mut found = Vec::new();
    for node in method
        .nodes
        .iter()
        .copied()
        .filter(|node| node.kind() == "method_invocation")
    {
        let named = node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "enableDefaultTyping");
        let Some(owner) = named.then(|| written_owner(context, own, node)).flatten() else {
            continue;
        };
        let Some(call) = context
            .resolver
            .resolve_call(node)
            .filter(|call| call.declaring == MAPPER)
        else {
            continue;
        };
        let line = invoke_line(context, node);
        let kinds: Vec<String> = call
            .method
            .parameters
            .iter()
            .map(|kind| names::simple(context, kind))
            .collect();
        let called = format!(
            "{}.enableDefaultTyping({})",
            names::binary(context, &owner),
            kinds.join(", ")
        );
        if found.contains(&(line, called.clone())) {
            continue;
        }
        let place = file_line(context, line);
        let label = &method.label;
        let message = format!("Unsafe Jackson deserialization configuration used in {label} {called} {place}");
        context.report_listed(
            PATTERN,
            node,
            line,
            message,
            called_place(context, node, &called),
            1,
            vec![label.clone()],
        );
        found.push((line, called));
    }
}

/// The settings of a `@JsonTypeInfo` that picks the class from the document, as SpotBugs prints them.
fn typed_by_class(context: &Context, member: Node) -> Option<String> {
    let modifiers = children(member).into_iter().find(|part| part.kind() == "modifiers")?;
    let annotation = children(modifiers).into_iter().find(|part| {
        let name = part.child_by_field_name("name").map(|name| context.text(name));
        part.kind() == "annotation"
            && name.is_some_and(|name| {
                simple_name(name) == "JsonTypeInfo"
                    && context
                        .resolver
                        .class_name(*part, name)
                        .is_none_or(|class| class == TYPED)
            })
    })?;
    let settings: Vec<(&str, String)> = named_children(annotation.child_by_field_name("arguments")?)
        .into_iter()
        .filter(|part| part.kind() == "element_value_pair")
        .filter_map(|pair| {
            let value = pair.child_by_field_name("value")?;
            let shown = match value.kind() {
                "class_literal" => {
                    let named = named_children(value).into_iter().next()?;
                    let class = context.resolver.class_name(value, context.text(named))?;
                    format!("L{};", names::binary(context, &class).replace('.', "/"))
                }
                _ => {
                    let text = context.resolver.constant_string(value);
                    text.unwrap_or_else(|| simple_name(context.text(value)).to_string())
                }
            };
            Some((context.text(pair.child_by_field_name("key")?), shown))
        })
        .collect();
    let by_class = settings
        .iter()
        .any(|(key, value)| *key == "use" && BY_CLASS.contains(&value.as_str()));
    let shown: Vec<String> = settings.iter().map(|(key, value)| format!("{key}={value}")).collect();
    by_class.then(|| shown.join(", "))
}

pub fn fields(context: &Context, own: &str, class: Node) {
    if !context.wants(&[PATTERN]) || !context.file.text.contains("JsonTypeInfo") {
        return;
    }
    let binary = names::binary(context, own);
    let report = |at: Node, name: &str, kind: Option<Type>, settings: &str| {
        let kind = kind.map(|kind| full(context, &kind)).unwrap_or_default();
        let message = format!(
            "Unsafe Jackson deserialization configuration used in {binary} on field {name} of type {kind} annotated \
             with @Lcom/fasterxml/jackson/annotation/JsonTypeInfo;({settings}) {binary}.{name} "
        );
        context.report_listed(
            PATTERN,
            at,
            0,
            message,
            format!("member:{binary}.{name}"),
            1,
            vec![binary.clone()],
        );
    };
    let components = (class.kind() == "record_declaration")
        .then(|| class.child_by_field_name("parameters"))
        .flatten()
        .map_or_default(children);
    for component in components {
        if let (Some(settings), Some(name)) = (
            typed_by_class(context, component),
            component.child_by_field_name("name"),
        ) {
            let kind = context.resolver.declared_type(component, None);
            report(component, context.text(name), kind, &settings);
        }
    }
    let constants = class_body(class).map_or_default(children);
    for constant in constants.into_iter().filter(|part| part.kind() == "enum_constant") {
        if let (Some(settings), Some(name)) = (typed_by_class(context, constant), constant.child_by_field_name("name"))
        {
            report(
                constant,
                context.text(name),
                Some(Type::Class(own.to_string(), Vec::new())),
                &settings,
            );
        }
    }
    let members = class_body(class).map_or_default(place::members);
    for member in members
        .into_iter()
        .filter(|member| matches!(member.kind(), "field_declaration" | "constant_declaration"))
    {
        let Some(settings) = typed_by_class(context, member) else {
            continue;
        };
        for declarator in declarators(member) {
            if let Some(name) = declarator.child_by_field_name("name") {
                let kind = context.resolver.declared_type(member, Some(declarator));
                report(member, context.text(name), kind, &settings);
            }
        }
    }
}
