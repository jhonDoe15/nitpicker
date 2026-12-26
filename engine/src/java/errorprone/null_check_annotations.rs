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
use crate::java::types::model::{flag, target};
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

/// What the annotations of a declaration say, by what javac puts them on.
#[derive(Default)]
struct Marks {
    on_type: Said,
    on_declaration: Said,
    /// One is of a class the engine does not read.
    unknown: bool,
}

/// What decides where javac puts an annotation written among the modifiers of a declaration.
struct Place<'t> {
    declaration: Node<'t>,
    /// The kind of element the declaration is, as a bit of `@Target`.
    element: u16,
    /// javac puts a type annotation written among the modifiers on the top level only of a simple (or generic) name;
    /// a qualified type takes it on its first part, and an enum constant has no type to put it on.
    is_simple: bool,
    /// The type is a type variable.
    is_variable: bool,
    /// An array or a copied component, where a wrong guess changes the answer.
    matters: bool,
}

/// The type a declaration writes, with the annotations before it.
fn written_type(declaration: Node) -> Option<Node> {
    match declaration.kind() {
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
    }
}

/// The annotations that stand where modifiers do, and the type without them: also those after a method's type
/// parameters and in front of a pattern's type.
fn annotations_and_type(declaration: Node) -> (Vec<Node>, Option<Node>) {
    let mut leading = modifiers(declaration).map_or_default(children);
    if declaration.kind() == "method_declaration" {
        leading.extend(children(declaration));
    }
    let mut written = written_type(declaration);
    if let Some(annotated) = written.filter(|written| written.kind() == "annotated_type") {
        leading.extend(children(annotated));
        written = named_children(annotated)
            .into_iter()
            .rfind(|part| !is_annotation(*part));
    }
    leading.retain(|part| is_annotation(*part));
    (leading, written)
}

/// What full or simple annotation names say: `Some(true)` non-null, `Some(false)` nullable, `None` nothing.
pub(super) fn said(names: &[String]) -> Option<bool> {
    let mut found = Said::default();
    for name in names {
        found.add(simple_name(name));
    }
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

impl Gate<'_> {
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
        let (leading, written) = annotations_and_type(declaration);
        let dimensions = declaration
            .child_by_field_name("dimensions")
            .or_else(|| declarator.and_then(|part| part.child_by_field_name("dimensions")));
        let place = self.place(declaration, written, dimensions.is_some(), element, copied);
        let mut marks = Marks::default();
        for name in leading.iter().filter_map(|part| part.child_by_field_name("name")) {
            self.add_leading(&place, self.text(name), &mut marks);
        }
        if marks.unknown && marks.on_declaration.non_null && marks.on_declaration.nullable {
            self.guess();
        }
        if let Some(written) = written {
            if dimensions.is_some_and(|part| self.text(written).contains('@') || self.text(part).contains('@')) {
                // Brackets after the name come first in the type: not modelled.
                self.guess();
            }
            self.add_type_marks(declaration, written, &mut marks.on_type);
        }
        marks.on_type.answer().or(marks.on_declaration.answer())
    }

    fn place<'t>(
        &self,
        declaration: Node<'t>,
        written: Option<Node>,
        has_dimensions: bool,
        element: u16,
        copied: bool,
    ) -> Place<'t> {
        let is_array = declaration.kind() == "spread_parameter"
            || has_dimensions
            || written.is_some_and(|written| written.kind() == "array_type");
        let is_variable = |written: Node| {
            written.kind() == "type_identifier" && type_parameter(self.file(), written, self.text(written)).is_some()
        };
        Place {
            declaration,
            element,
            is_simple: !is_array && declaration.kind() != "enum_constant" && written.is_some_and(is_simply_named),
            is_variable: written.is_some_and(is_variable),
            matters: is_array || copied,
        }
    }

    /// Takes up an annotation that stands where modifiers do.
    fn add_leading(&self, place: &Place, written: &str, marks: &mut Marks) {
        let simple = simple_name(written);
        if !non_null(simple) && !nullable(simple) {
            return;
        }
        let full = self.resolver().class_name(place.declaration, written);
        let full = full.unwrap_or_else(|| written.to_string());
        let info = self.index().get(&full);
        let known = info
            .filter(|info| info.flags & flag::ANNOTATION != 0)
            .map(|info| info.targets);
        let Some(targets) = known.or_else(|| known_targets(&full)) else {
            // A class the engine does not read: where it applies matters on an array, a copied component, a
            // qualified type, or next to another annotation.
            if place.matters || !place.is_simple {
                self.guess();
            }
            marks.unknown = true;
            marks.on_declaration.add(simple);
            return;
        };
        let declared =
            place.declaration.kind() == "enum_constant" || targets.is_none_or(|bits| bits & place.element != 0);
        if declared {
            marks.on_declaration.add(simple);
        }
        // On a type variable javac keeps an annotation that may also sit on the declaration off the type.
        let type_use = targets.is_some_and(|bits| bits & target::bit("TYPE_USE") != 0);
        if place.is_simple && type_use && !(place.is_variable && declared) {
            marks.on_type.add(simple);
        }
    }

    /// Takes up the annotations inside the type that are on its top level.
    fn add_type_marks(&self, declaration: Node, written: Node, on_type: &mut Said) {
        if declaration.kind() == "spread_parameter" {
            let after = &self.file_text()[written.end_byte()..];
            let before = after.split("...").next().unwrap_or_default();
            for word in before.split('@').skip(1) {
                let name: String = word
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '.')
                    .collect();
                on_type.add(simple_name(&name));
            }
            return;
        }
        let annotations = if written.kind() == "array_type" {
            let dimensions = written.child_by_field_name("dimensions").map_or_default(children);
            let outer = dimensions.into_iter().take_while(|part| part.kind() != "[");
            outer.filter(|part| is_annotation(*part)).collect()
        } else {
            top_annotations(written)
        };
        for name in annotations.iter().filter_map(|part| part.child_by_field_name("name")) {
            on_type.add(simple_name(self.text(name)));
        }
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
            .map_or_default(top_annotations),
        "scoped_type_identifier" | "annotated_type" => children(written)
            .into_iter()
            .filter(|part| is_annotation(*part))
            .collect(),
        _ => Vec::new(),
    }
}
