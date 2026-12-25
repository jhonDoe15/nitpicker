//! RedundantNullCheck: what the nullness annotations of a declaration of this file say, the way Error Prone's
//! `NullnessAnnotations.fromAnnotationsOn` reads its symbol: the type annotations on the top level of the variable's
//! (or the method result's) type first, and only when they name nothing, the declaration annotations. Within one of
//! the two, a non-null name beats a nullable one.
//!
//! Which of the two an annotation written among the modifiers is follows its `@Target`: a declaration one when it may
//! sit on that kind of element (or has no `@Target`), a type one when it lists `TYPE_USE`. On an array a type
//! annotation among the modifiers is on the element type; only one written before the first `[]` of the type (or before
//! the `...` of a varargs parameter) is on the array itself.
use super::null_check_gate::{Gate, non_null, nullable};
use crate::engine::source::{children, named_children};
use crate::java::helpers::{modifiers, simple_name};
use crate::java::types::model::target;
use crate::java::types::scope::type_parameter;
use tree_sitter::Node;

/// What a set of annotation names says: `Some(true)` non-null, `Some(false)` nullable, `None` nothing.
#[derive(Default)]
struct Said {
    non_null: bool,
    nullable: bool,
}

impl Said {
    fn add(&mut self, name: &str) {
        self.non_null |= non_null(name);
        self.nullable |= nullable(name);
    }

    fn answer(&self) -> Option<bool> {
        (self.non_null || self.nullable).then_some(self.non_null)
    }
}

/// What full or simple annotation names say: `Some(true)` non-null, `Some(false)` nullable, `None` nothing.
pub(super) fn said(names: &[String]) -> Option<bool> {
    let mut found = Said::default();
    names.iter().for_each(|name| found.add(simple_name(name)));
    found.answer()
}

fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "marker_annotation" | "annotation")
}

/// The `@Target` of widely used nullness annotations, for a run whose class path lacks them: `Some(None)` for one
/// without `@Target`.
fn known_targets(name: &str) -> Option<Option<u16>> {
    let declarations = ["FIELD", "METHOD", "PARAMETER", "LOCAL_VARIABLE"]
        .iter()
        .fold(0, |bits, name| bits | target::bit(name));
    match name {
        "lombok.NonNull" => Some(Some(declarations | target::bit("TYPE_USE"))),
        "org.jspecify.annotations.Nullable" | "org.jspecify.annotations.NonNull" => Some(Some(target::bit("TYPE_USE"))),
        "javax.annotation.Nonnull" | "javax.annotation.Nullable" | "javax.annotation.CheckForNull" => Some(None),
        _ => None,
    }
}

/// The element kind javac checks a declaration annotation's `@Target` against.
pub(super) fn element_bit(declaration: Node) -> u16 {
    match declaration.kind() {
        "field_declaration" | "enum_constant" | "constant_declaration" => target::bit("FIELD"),
        "method_declaration" | "annotation_type_element_declaration" => target::bit("METHOD"),
        "formal_parameter" | "spread_parameter" | "catch_formal_parameter" => target::bit("PARAMETER"),
        _ => target::bit("LOCAL_VARIABLE"),
    }
}

impl<'a> Gate<'a> {
    /// Whether a declaration's annotations make it non-null (`Some(true)`) or nullable (`Some(false)`) for Error Prone.
    pub(super) fn annotated(&self, declaration: Node, declarator: Option<Node>) -> Option<bool> {
        self.annotated_as(declaration, declarator, element_bit(declaration), false)
    }

    /// `annotated`, for a declaration that javac copies to an element of another kind (a record component to its
    /// field, accessor and constructor parameter): only annotations whose `@Target` allows that kind, or `TYPE_USE`,
    /// are copied.
    pub(super) fn annotated_as(
        &self,
        declaration: Node,
        declarator: Option<Node>,
        element: u16,
        copied: bool,
    ) -> Option<bool> {
        let mut leading: Vec<Node> = modifiers(declaration)
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter(|part| is_annotation(*part))
            .collect();
        let mut written = match declaration.kind() {
            "enum_constant" => None,
            "instanceof_expression" => declaration.child_by_field_name("right"),
            "type_pattern" | "record_pattern_component" => named_children(declaration)
                .into_iter()
                .find(|part| part.kind() != "modifiers"),
            // A union type has no top level to annotate; one alternative is the type itself.
            "catch_formal_parameter" => children(declaration)
                .into_iter()
                .find(|part| part.kind() == "catch_type")
                .map(|types| match named_children(types).as_slice() {
                    [only] => *only,
                    _ => types,
                }),
            "spread_parameter" => children(declaration)
                .into_iter()
                .find(|part| part.is_named() && !matches!(part.kind(), "modifiers" | "variable_declarator")),
            _ => declaration.child_by_field_name("type"),
        };
        // Annotations after a method's type parameters, or in front of a pattern's type, stand where modifiers do.
        if declaration.kind() == "method_declaration" {
            leading.extend(children(declaration).into_iter().filter(|part| is_annotation(*part)));
        }
        if let Some(annotated) = written.filter(|written| written.kind() == "annotated_type") {
            leading.extend(children(annotated).into_iter().filter(|part| is_annotation(*part)));
            written = named_children(annotated)
                .into_iter()
                .rev()
                .find(|part| !is_annotation(*part));
        }
        let spread = declaration.kind() == "spread_parameter";
        let dimensions = declaration
            .child_by_field_name("dimensions")
            .or_else(|| declarator.and_then(|part| part.child_by_field_name("dimensions")));
        let array = spread || dimensions.is_some() || written.is_some_and(|written| written.kind() == "array_type");
        let variable = written.is_some_and(|written| {
            written.kind() == "type_identifier" && type_parameter(self.file(), written, self.text(written)).is_some()
        });
        // javac puts a type annotation written among the modifiers on the top level only of a simple (or generic) name;
        // a qualified type takes it on its first part, and an enum constant has no type to put it on.
        let simple_type = !array && declaration.kind() != "enum_constant" && written.is_some_and(is_simply_named);
        let (mut on_type, mut on_declaration) = (Said::default(), Said::default());
        let mut unknown = false;
        for annotation in leading {
            let Some(name) = annotation.child_by_field_name("name") else {
                continue;
            };
            let written_name = self.text(name);
            if !non_null(simple_name(written_name)) && !nullable(simple_name(written_name)) {
                continue;
            }
            let full = self
                .resolver()
                .class_name(declaration, written_name)
                .unwrap_or_else(|| written_name.to_string());
            let known = self
                .index()
                .get(&full)
                .filter(|info| info.flags & crate::java::types::model::flag::ANNOTATION != 0)
                .map(|info| info.targets);
            let Some(targets) = known.or_else(|| known_targets(&full)) else {
                // A class the engine does not read: where it applies matters on an array, a copied component, a
                // qualified type, or next to another annotation.
                if array || copied || !simple_type {
                    self.guess();
                }
                unknown = true;
                on_declaration.add(simple_name(written_name));
                continue;
            };
            if declaration.kind() == "enum_constant" {
                on_declaration.add(simple_name(written_name));
                continue;
            }
            let declared = targets.is_none_or(|bits| bits & element != 0);
            let type_use = targets.is_some_and(|bits| bits & target::bit("TYPE_USE") != 0);
            if declared {
                on_declaration.add(simple_name(written_name));
            }
            // On a type variable javac keeps an annotation that may also sit on the declaration off the type.
            if simple_type && type_use && !(variable && declared) {
                on_type.add(simple_name(written_name));
            }
        }
        if unknown && on_declaration.non_null && on_declaration.nullable {
            self.guess();
        }
        let Some(written) = written else {
            return on_type.answer().or(on_declaration.answer());
        };
        if dimensions.is_some()
            && (self.text(written).contains('@') || dimensions.is_some_and(|part| self.text(part).contains('@')))
        {
            // Brackets after the name come first in the type: not modelled.
            self.guess();
        }
        if spread {
            let at = written.end_byte();
            let before = self.file_text()[at..].split("...").next().unwrap_or_default();
            for word in before.split('@').skip(1) {
                let name: String = word
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
                    .collect();
                on_type.add(simple_name(&name));
            }
        } else if written.kind() == "array_type" {
            let outer = written.child_by_field_name("dimensions");
            for part in outer
                .map(children)
                .unwrap_or_default()
                .into_iter()
                .take_while(|part| part.kind() != "[")
            {
                if let Some(name) = is_annotation(part).then(|| part.child_by_field_name("name")).flatten() {
                    on_type.add(simple_name(self.text(name)));
                }
            }
        } else {
            for annotation in top_annotations(written) {
                if let Some(name) = annotation.child_by_field_name("name") {
                    on_type.add(simple_name(self.text(name)));
                }
            }
        }
        on_type.answer().or(on_declaration.answer())
    }
}

/// A type written as a simple name, with or without type arguments.
fn is_simply_named(written: Node) -> bool {
    match written.kind() {
        "generic_type" => named_children(written)
            .into_iter()
            .next()
            .is_some_and(|name| name.kind() == "type_identifier"),
        "type_identifier" | "integral_type" | "floating_point_type" | "boolean_type" => true,
        _ => false,
    }
}

/// The annotations written inside a type on its top level: before the last name of a qualified type.
fn top_annotations(written: Node) -> Vec<Node> {
    match written.kind() {
        "generic_type" => named_children(written)
            .into_iter()
            .next()
            .map(top_annotations)
            .unwrap_or_default(),
        "scoped_type_identifier" | "annotated_type" => children(written)
            .into_iter()
            .filter(|part| is_annotation(*part))
            .collect(),
        _ => Vec::new(),
    }
}
