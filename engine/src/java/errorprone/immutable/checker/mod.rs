//! ImmutableChecker (`Immutable`): a class that carries `@Immutable`, or inherits it from a supertype, must hold only
//! values that cannot change; lambdas, method references and anonymous classes of `@Immutable` interfaces must not
//! capture state that can; and every `@ImmutableTypeParameter` must be given an immutable type.
use super::super::Context;
use super::classes::{Reporter, declaration_name, fields_immutable, for_type, keyword, own_type};
use super::safety::{Marker, marker};
use super::vars::accepted;
use super::written::Decl;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::children;
use crate::java::types::model::flag;
use tree_sitter::Node;

mod closed;
mod infer;
mod scope;
mod uses;

pub(super) const NAME: &str = "Immutable";
const CLASSES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

pub fn immutable_checker(context: &Context, node: Node) {
    let index = context.resolver.index;
    if !index.has(flag::IMMUTABLE_NAME) && !index.has(flag::IMMUTABLE_PARAMETER_NAME) {
        return;
    }
    let kind = node.tag();
    let anonymous = matches!(kind, "object_creation_expression" | "enum_constant")
        && super::classes::scan_root(node).kind() == "class_body";
    if kind == "annotation" {
        return suppression(context, node);
    }
    let wanted = CLASSES.contains(&kind)
        || anonymous
        || matches!(
            kind,
            "object_creation_expression"
                | "lambda_expression"
                | "method_reference"
                | "method_invocation"
                | "explicit_constructor_invocation"
        );
    if !wanted || context.suppressed(NAME, node) {
        return;
    }
    match kind {
        "lambda_expression" => uses::lambda(context, node),
        "method_reference" => uses::reference(context, node),
        "method_invocation" | "explicit_constructor_invocation" => uses::invocation(context, node),
        "object_creation_expression" => {
            uses::creation(context, node);
            if anonymous {
                class(context, node);
            }
        }
        _ => class(context, node),
    }
}

/// A `@SuppressWarnings` whose names are not all string literals: javac folds constants the engine does not, so
/// Error Prone answers for the file.
fn suppression(context: &Context, node: Node) {
    let named = node
        .child_by_field_name("name")
        .is_some_and(|name| matches!(context.text(name), "SuppressWarnings" | "java.lang.SuppressWarnings"));
    let Some(arguments) = node.child_by_field_name("arguments").filter(|_| named) else {
        return;
    };
    let mut pending = vec![arguments];
    while let Some(part) = pending.pop() {
        match part.kind() {
            "annotation_argument_list" | "element_value_array_initializer" => {
                pending.extend(crate::engine::source::named_children(part));
            }
            "element_value_pair" => pending.extend(part.child_by_field_name("value")),
            "string_literal" => {}
            kind if kind.ends_with("comment") => {}
            _ => return context.hand_back(NAME, node),
        }
    }
}

/// `matchClass`.
fn class(context: &Context, node: Node) {
    let index = context.resolver.index;
    let Some(name) = declaration_name(context, node) else {
        return;
    };
    let Some(info) = index.get(&name) else { return };
    uses::clauses(context, node);
    if matches!(node.kind(), "object_creation_expression" | "enum_constant") {
        return anonymous(context, node, &name);
    }
    let Some(annotation) = marker(context, &name) else {
        return;
    };
    if trusted(&annotation) {
        return;
    }
    if let Some(message) = wrong_container(context, node, &annotation) {
        context.report_always(NAME, keyword(node), &message);
        return;
    }
    let own_name = scope::javac_name(&name);
    let type_name = scope::javac_name(&annotation.type_name);
    let describe = |why: &str| describe_class(&own_name, &type_name, why);
    let reporter = Reporter {
        check: NAME,
        names: &[NAME],
        describe: &describe,
        unsure: false,
    };
    let containers = scope::container_parameters(context, &name);
    let why = for_type(context, &reporter, Some(node), &name, &own_type(info), &containers);
    if let Some(above) = scope::immutable_supertype(context, &name).filter(|_| scope::local(node)) {
        closed::closed_types(context, node, &above.name(), &[]);
    }
    if let Some(why) = why {
        context.report_always(NAME, keyword(node), &describe(&why.join(", ")));
    }
}

/// What is wrong with the type parameters the annotation names in its `containerOf`.
fn wrong_container(context: &Context, class: Node, annotation: &super::safety::Marker) -> Option<String> {
    let held = &annotation.container_of;
    let own: Vec<(String, usize)> = type_parameters(context, class);
    let is_own = |name: &&String| own.iter().any(|(parameter, _)| parameter == *name);
    let missing: Vec<&str> = held.iter().filter(|name| !is_own(name)).map(String::as_str).collect();
    if !missing.is_empty() {
        let names = missing.join("', '");
        return Some(format!("could not find type(s) referenced by containerOf: {names}"));
    }
    let both = java_hash_order(&own)
        .into_iter()
        .filter(|(parameter, at)| held.contains(parameter) && accepted(context, parameter, &Decl::Source(*at)));
    let both: Vec<String> = both.map(|(parameter, _)| parameter).collect();
    (!both.is_empty()).then(|| {
        let names = both.join("', '");
        format!("using both @ImmutableTypeParameter and containerOf is redundant: {names}")
    })
}

fn describe_class(own: &str, type_name: &str, why: &str) -> String {
    if own == type_name {
        format!("type annotated with @Immutable could not be proven immutable: {why}")
    } else {
        format!("Class extends @Immutable type {type_name}, but is not immutable: {why}")
    }
}

/// The declarations of known immutable types are trusted.
fn trusted(annotation: &Marker) -> bool {
    super::super::immutable_known::IMMUTABLE.iter().any(|(name, held)| {
        *name == annotation.type_name
            && held.len() == annotation.container_of.len()
            && held
                .iter()
                .all(|one| annotation.container_of.iter().any(|own| own == one))
    })
}

/// The type parameters the declaration writes, with where each starts.
fn type_parameters(context: &Context, node: Node) -> Vec<(String, usize)> {
    let list = children(node).into_iter().find(|part| part.kind() == "type_parameters");
    list.map_or_default(children)
        .into_iter()
        .filter(|part| part.kind() == "type_parameter")
        .filter_map(|part| {
            let name = children(part)
                .into_iter()
                .find(|inner| matches!(inner.kind(), "type_identifier" | "identifier"))?;
            Some((context.text(name).to_string(), part.start_byte()))
        })
        .collect()
}

/// The order a `java.util.HashMap` with the default capacity walks string keys in.
fn java_hash_order(entries: &[(String, usize)]) -> Vec<(String, usize)> {
    let hash = |text: &str| {
        let code = text
            .encode_utf16()
            .fold(0i32, |sum, unit| sum.wrapping_mul(31).wrapping_add(i32::from(unit))) as u32;
        code ^ (code >> 16)
    };
    let mut size = 16u32;
    while (entries.len() as u32) > size * 3 / 4 {
        size *= 2;
    }
    let mut ordered: Vec<(u32, usize, &(String, usize))> = entries
        .iter()
        .enumerate()
        .map(|(at, entry)| (hash(&entry.0) & (size - 1), at, entry))
        .collect();
    ordered.sort_by_key(|(bucket, at, _)| (*bucket, *at));
    ordered.into_iter().map(|(_, _, entry)| entry.clone()).collect()
}

/// `handleAnonymousClass`.
fn anonymous(context: &Context, node: Node, name: &str) {
    let Some(above) = scope::immutable_supertype(context, name) else {
        return;
    };
    closed::closed_types(context, node, &above.name(), &[]);
    let containers = scope::container_parameters(context, name);
    let shown = scope::shown(context, &above, name);
    let describe = |why: &str| format!("Class extends @Immutable type {shown}, but is not immutable: {why}");
    let written = node
        .child_by_field_name("type")
        .filter(|_| node.kind() == "object_creation_expression");
    let unsure = written.is_some_and(|kind| uses::diamond(kind) || scope::unsure_arguments(context, kind));
    let reporter = Reporter {
        check: NAME,
        names: &[NAME],
        describe: &describe,
        unsure,
    };
    let Some(info) = context.resolver.index.get(name) else {
        return;
    };
    fields_immutable(context, &reporter, Some(node), name, &own_type(info), &containers);
}
