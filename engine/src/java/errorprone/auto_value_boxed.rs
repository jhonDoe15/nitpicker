//! AutoValueBoxedValues: an abstract getter of an `@AutoValue` class that returns a boxed primitive and is not
//! `@Nullable`. The fix unboxes the getter, and with it the matching setter and getter of the `@AutoValue.Builder`, or
//! else the matching parameter of a trivial factory method; one row per fixed getter, each with the whole class's fix.
use super::Context;
use super::auto_value_boxed_parts::{class_shape, nullable_declaration, suppressed_here, written_shape};
use super::fixes::Fix;
use super::hierarchy::{declared_method, formals, super_methods};
use super::members::members;
use super::nodes::name_position;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{named_children, parent};
use crate::java::errorprone::parts::name_text;
use crate::java::helpers::has_modifier;
use crate::java::types::model::{Type, target};
use tree_sitter::Node;

const CHECK: &str = "AutoValueBoxedValues";
const MESSAGE: &str = "AutoValue instances should not usually contain boxed types that are not Nullable. We recommend removing the unnecessary boxing.";
const AUTO_VALUE: &str = "com.google.auto.value.AutoValue";
const BUILDER: &str = "com.google.auto.value.AutoValue.Builder";
const CLASS_KINDS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

struct Getter<'t> {
    method: Node<'t>,
    fix: Fix,
}

fn methods<'t>(class: Node<'t>) -> Vec<Node<'t>> {
    let Some(body) = class.child_by_field_name("body") else {
        return Vec::new();
    };
    members(body)
        .into_iter()
        .filter(|member| member.kind() == "method_declaration")
        .collect()
}

/// The `ABSTRACT` flag of the method's symbol: written, or implied for an interface method without a body.
fn is_abstract(method: Node) -> bool {
    has_modifier(method, "abstract")
        || (parent(method).is_some_and(|body| body.kind() == "interface_body")
            && method.child_by_field_name("body").is_none())
}

fn returned<'t>(method: Node<'t>) -> Option<Node<'t>> {
    method.child_by_field_name("type")
}

/// The primitive a boxed type unboxes to; a type variable unboxes as its bound does.
fn unboxed(context: &Context, kind: Node) -> Option<&'static str> {
    if matches!(
        kind.kind(),
        "integral_type" | "floating_point_type" | "boolean_type" | "void_type"
    ) {
        return None;
    }
    match context.resolver.written(kind, false)?.erased().unboxed_or_same() {
        Type::Primitive(name) => Some(name),
        _ => None,
    }
}

fn unbox_edit(context: &Context, kind: Node, fix: &mut Fix) {
    if let Some(primitive) = unboxed(context, kind) {
        *fix = std::mem::take(fix).and(kind.start_byte(), kind.end_byte(), primitive);
    }
}

fn getter_prefix(context: &Context, getter: Node) -> &'static str {
    let name = context.text(getter.child_by_field_name("name").unwrap_or(getter));
    if name.starts_with("get") && name != "get" {
        "get"
    } else if name.starts_with("is")
        && name != "is"
        && returned(getter).is_some_and(|kind| kind.kind() == "boolean_type")
    {
        "is"
    } else {
        ""
    }
}

/// `java.beans.Introspector.decapitalize`.
fn decapitalize(name: &str) -> String {
    let mut characters = name.chars();
    match (characters.next(), characters.next()) {
        (Some(first), Some(second)) if first.is_uppercase() && second.is_uppercase() => name.to_string(),
        (Some(first), _) => first.to_lowercase().chain(name[first.len_utf8()..].chars()).collect(),
        _ => name.to_string(),
    }
}

fn same_property(context: &Context, getter: Node, setter: Node, all_prefixed: bool) -> bool {
    let mut property = name_text(context, getter).to_string();
    if all_prefixed {
        property = decapitalize(&property[getter_prefix(context, getter).len()..]);
    }
    let setter = name_text(context, setter);
    let Some(first) = property.chars().next() else {
        return setter == property;
    };
    setter == property || setter == format!("set{}{}", first.to_ascii_uppercase(), &property[first.len_utf8()..])
}

fn trivial_factory(context: &Context, method: Node, getters: usize) -> Option<bool> {
    let parameters = formals(method);
    let body = method.child_by_field_name("body")?;
    let statements = named_children(body)
        .into_iter()
        .filter(|part| !matches!(part.kind(), "line_comment" | "block_comment"))
        .collect::<Vec<_>>();
    if parameters.len() != getters || statements.len() != 1 || statements[0].kind() != "return_statement" {
        return Some(false);
    }
    let Some(value) = named_children(statements[0])
        .into_iter()
        .find(|part| !matches!(part.kind(), "line_comment" | "block_comment"))
    else {
        return Some(false);
    };
    if value.kind() != "object_creation_expression" {
        return Some(false);
    }
    let arguments = value
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default();
    let arguments: Vec<Node> = arguments
        .into_iter()
        .filter(|part| !matches!(part.kind(), "line_comment" | "block_comment"))
        .collect();
    if arguments.iter().any(|argument| argument.kind() != "identifier") {
        return Some(false);
    }
    let names: Vec<&str> = parameters
        .iter()
        .map(|parameter| name_text(context, *parameter))
        .collect();
    let passed: Vec<&str> = arguments.iter().map(|argument| context.text(*argument)).collect();
    Some(names == passed)
}

fn parameter_type<'t>(parameter: Node<'t>) -> Option<Node<'t>> {
    (parameter.kind() == "formal_parameter" && parameter.child_by_field_name("dimensions").is_none())
        .then(|| parameter.child_by_field_name("type"))
        .flatten()
}

fn fix_parameter(context: &Context, parameter: Node, fix: &mut Fix) {
    if let Some(kind) = parameter_type(parameter) {
        if !nullable_declaration(context, parameter, target::bit("PARAMETER")) {
            unbox_edit(context, kind, fix);
        }
    }
}

fn builder_methods(context: &Context, builder: Node, getters: &mut [Getter]) {
    let own = class_shape(context, builder);
    let all_prefixed = getters
        .iter()
        .all(|getter| !getter_prefix(context, getter.method).is_empty());
    for setter in methods(builder) {
        let parameters = formals(setter);
        let same = returned(setter).and_then(|kind| written_shape(context, kind));
        if !is_abstract(setter) || parameters.len() != 1 || same.is_none() || same != own {
            continue;
        }
        match suppressed_here(context, setter) {
            Some(false) => {}
            Some(true) => continue,
            None => {
                context.hand_back(CHECK, setter);
                continue;
            }
        }
        if let Some(getter) = getters
            .iter_mut()
            .find(|getter| !getter.fix.is_empty() && same_property(context, getter.method, setter, all_prefixed))
        {
            fix_parameter(context, parameters[0], &mut getter.fix);
        }
    }
    for method in methods(builder) {
        if !is_abstract(method) || !formals(method).is_empty() {
            continue;
        }
        let shown = returned(method).and_then(|kind| written_shape(context, kind));
        let found = getters.iter_mut().find(|getter| {
            !getter.fix.is_empty()
                && name_text(context, getter.method) == name_text(context, method)
                && shown.is_some()
                && returned(getter.method).and_then(|kind| written_shape(context, kind)) == shown
        });
        if let (Some(getter), Some(kind)) = (found, returned(method)) {
            unbox_edit(context, kind, &mut getter.fix);
        }
    }
}

fn factory_methods(context: &Context, class: Node, getters: &mut [Getter]) {
    let own = class_shape(context, class);
    let count = getters.len();
    let factory = methods(class).into_iter().find(|method| {
        has_modifier(*method, "static")
            && own.is_some()
            && returned(*method).and_then(|kind| written_shape(context, kind)) == own
            && trivial_factory(context, *method, count) == Some(true)
    });
    let Some(factory) = factory else { return };
    let parameters = formals(factory);
    for (getter, parameter) in getters.iter_mut().zip(parameters) {
        if !getter.fix.is_empty() {
            fix_parameter(context, parameter, &mut getter.fix);
        }
    }
}

pub fn auto_value_boxed_values(context: &Context, class: Node) {
    if !CLASS_KINDS.contains(&class.tag())
        || !context
            .resolver
            .annotation_names(class)
            .iter()
            .any(|name| name == AUTO_VALUE)
    {
        return;
    }
    let body = class.child_by_field_name("body");
    let builder = body.map(members).unwrap_or_default().into_iter().find(|member| {
        CLASS_KINDS.contains(&member.kind())
            && context
                .resolver
                .annotation_names(*member)
                .iter()
                .any(|name| name == BUILDER)
    });
    let builder_shape = builder.and_then(|builder| class_shape(context, builder));
    let mut getters: Vec<Getter> = Vec::new();
    for method in methods(class) {
        if !is_abstract(method) || !formals(method).is_empty() {
            continue;
        }
        let to_builder = builder_shape.is_some()
            && !has_modifier(method, "static")
            && returned(method).and_then(|kind| written_shape(context, kind)) == builder_shape;
        if to_builder {
            continue;
        }
        let mut fix = Fix::new();
        if let Some(kind) = returned(method) {
            let suppressed = suppressed_here(context, method);
            if suppressed.is_none() {
                context.hand_back(CHECK, method);
                return;
            }
            if unboxed(context, kind).is_some()
                && suppressed == Some(false)
                && !nullable_declaration(context, method, target::bit("METHOD"))
            {
                let Some((origin, declared)) = declared_method(context, method) else {
                    context.hand_back(CHECK, method);
                    return;
                };
                if super_methods(context.resolver.index, origin, declared).is_empty()
                    && method.child_by_field_name("dimensions").is_none()
                {
                    unbox_edit(context, kind, &mut fix);
                }
            }
        }
        getters.push(Getter { method, fix });
    }
    if getters.iter().all(|getter| getter.fix.is_empty()) {
        return;
    }
    match builder {
        Some(builder) => builder_methods(context, builder, &mut getters),
        None => factory_methods(context, class, &mut getters),
    }
    for getter in getters.iter().filter(|getter| !getter.fix.is_empty()) {
        context.report_fixed(
            CHECK,
            getter.method,
            name_position(getter.method),
            MESSAGE,
            std::slice::from_ref(&getter.fix),
        );
    }
}
