//! The fixes of JSpecifyUnrecognizedAnnotationLocation (NullAway 0.14.2, MIT licence, Copyright (c) 2026 Uber
//! Technologies, Inc.): remove the annotation, or move it to the bound of a wildcard or type parameter, or onto the
//! inner type a qualified name names.
use super::super::Context;
use super::super::fixes::Fix;
use super::locations::{is_annotation, is_nullness};
use crate::engine::source::{children, named_children};

use crate::java::annotations_run::Written;
use tree_sitter::Node;

/// Where an annotation stands, as NullAway names it in the message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Location {
    Primitive,
    LocalVariable,
    EnumConstant,
    ExceptionParameter,
    Receiver,
    Pattern,
    InstanceOf,
    Cast,
    ObjectCreation,
    ArrayCreation,
    MethodReference,
    Supertype,
    Thrown,
    ClassDeclaration,
    ConstructorResult,
    TypeParameter,
    Wildcard,
    OuterType,
    AnnotationMember,
}

impl Location {
    pub(super) fn phrase(self) -> &'static str {
        match self {
            Location::Primitive => "on a primitive type",
            Location::LocalVariable => "on the root type of a local variable",
            Location::EnumConstant => "on the type of an enum constant",
            Location::ExceptionParameter => "on the type of an exception parameter",
            Location::Receiver => "on the type of a receiver parameter",
            Location::Pattern => "on a type in a pattern",
            Location::InstanceOf => "on the type after an instanceof operator",
            Location::Cast => "on the root type of a cast",
            Location::ObjectCreation => "on the root type of an object creation expression",
            Location::ArrayCreation => "on the array type of an array creation expression",
            Location::MethodReference => "on the root type of a method reference",
            Location::Supertype => "on a supertype in a class declaration",
            Location::Thrown => "on a thrown exception type",
            Location::ClassDeclaration => "on a class declaration",
            Location::ConstructorResult => "on the result type of a constructor",
            Location::TypeParameter => "directly on a type parameter declaration",
            Location::Wildcard => "directly on a wildcard",
            Location::OuterType => "on the outer type qualifying an inner type",
            Location::AnnotationMember => "on the return type of an annotation interface member",
        }
    }

    pub(super) fn covers_nested(self) -> bool {
        matches!(
            self,
            Location::Receiver | Location::Pattern | Location::InstanceOf | Location::AnnotationMember
        )
    }
}

/// The named children of a node without its comments, as javac's tree has none.
pub(super) fn parts(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|part| !matches!(part.kind(), "line_comment" | "block_comment"))
        .collect()
}

/// An annotation's name as written, without the comments between its parts.
pub(super) fn without_comments(written: &str) -> String {
    let mut kept = String::new();
    let mut rest = written;
    while let Some(at) = rest.find("/*").into_iter().chain(rest.find("//")).min() {
        kept.push_str(&rest[..at]);
        let block = rest[at..].starts_with("/*");
        let end = if block {
            rest[at..].find("*/").map(|end| at + end + 2)
        } else {
            rest[at..].find('\n').map(|end| at + end)
        };
        rest = end.map_or("", |end| &rest[end..]);
    }
    kept.push_str(rest);
    kept
}

/// A nullness annotation as written: a tree node, or text the grammar masks after a multi-catch `|`.
pub(super) struct Moving<'t> {
    pub(super) scope: Node<'t>,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) written: String,
}

impl<'t> Moving<'t> {
    pub(super) fn of(context: &Context, annotation: Node<'t>) -> Option<Self> {
        let name = annotation.child_by_field_name("name")?;
        Some(Moving {
            scope: annotation,
            start: annotation.start_byte(),
            end: annotation.end_byte(),
            written: context.text(name).to_string(),
        })
    }

    pub(super) fn written(context: &Context, scope: Node<'t>, written: &Written) -> Self {
        let name: String = context.file.text[written.name.0..written.name.1]
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        Moving {
            scope,
            start: written.start,
            end: written.end,
            written: name,
        }
    }
}

pub(super) fn fix(context: &Context, moving: &Moving, location: Location, anchor: Option<Node>, count: usize) -> Fix {
    let text = &context.file.text;
    let mut end = moving.end;
    while matches!(text.as_bytes().get(end), Some(b' ' | b'\t')) {
        end += 1;
    }
    let removed = Fix::new().delete(moving.start, end);
    let source = &text[moving.start..moving.end];
    let Some(anchor) = anchor.filter(|_| count == 1) else {
        return removed;
    };
    let moved = match location {
        Location::Wildcard => wildcard(context, anchor, moving, source),
        Location::TypeParameter => type_parameter(context, anchor, moving, source),
        Location::OuterType => selected(context, anchor, moving, source),
        _ => None,
    };
    match moved {
        Some(moved) => removed.merged(moved),
        None => removed,
    }
}

fn wildcard(context: &Context, wildcard: Node, moving: &Moving, source: &str) -> Option<Fix> {
    let parts = children(wildcard);
    if parts.iter().any(|part| part.kind() == "super") {
        return None;
    }
    if parts.iter().any(|part| part.kind() == "extends") {
        let bound = parts
            .iter()
            .rev()
            .find(|part| part.is_named() && !is_annotation(**part) && !part.kind().ends_with("comment"))?;
        return bound_fix(context, *bound, moving, source);
    }
    Some(Fix::new().insert(wildcard.end_byte(), format!(" extends {source} Object")))
}

fn type_parameter(context: &Context, parameter: Node, moving: &Moving, source: &str) -> Option<Fix> {
    let Some(bound) = parts(parameter).into_iter().find(|part| part.kind() == "type_bound") else {
        return Some(Fix::new().insert(parameter.end_byte(), format!(" extends {source} Object")));
    };
    match parts(bound).as_slice() {
        [only] => bound_fix(context, *only, moving, source),
        _ => None,
    }
}

/// `annotateBound`: the annotation goes on the type the bound names.
fn bound_fix(context: &Context, bound: Node, moving: &Moving, source: &str) -> Option<Fix> {
    let mut core = bound;
    while core.kind() == "annotated_type" {
        core = parts(core).into_iter().find(|part| !is_annotation(*part))?;
    }
    if core.kind() == "array_type" {
        let first = core
            .child_by_field_name("dimensions")
            .and_then(|dimensions| first_bracket(context, dimensions));
        if first.unwrap_or(false) {
            return None;
        }
        let mut element = core;
        while matches!(element.kind(), "array_type" | "annotated_type") {
            element = if element.kind() == "array_type" {
                element.child_by_field_name("element")?
            } else {
                parts(element).into_iter().find(|part| !is_annotation(*part))?
            };
        }
        return Some(Fix::new().insert(element.end_byte(), format!(" {source}")));
    }
    if occupied(context, bound, moving, &[]) {
        return None;
    }
    match selected_name(bound) {
        Some(name) => Some(Fix::new().insert(name.start_byte(), format!("{source} "))),
        None => Some(Fix::new().insert(bound.start_byte(), format!("{source} "))),
    }
}

/// Whether the annotations before the first bracket of a dimensions node hold a nullness one.
fn first_bracket(context: &Context, dimensions: Node) -> Option<bool> {
    let mut found = false;
    for part in children(dimensions) {
        if part.kind() == "[" {
            return Some(found);
        }
        found |= is_annotation(part)
            && Moving::of(context, part).is_some_and(|written| is_nullness(context, part, &written.written));
    }
    None
}

fn selected(context: &Context, anchor: Node, moving: &Moving, source: &str) -> Option<Fix> {
    let name = selected_name(anchor)?;
    if occupied(context, anchor, moving, &[]) {
        return None;
    }
    Some(Fix::new().insert(name.start_byte(), format!("{source} ")))
}

/// The last name of the qualified name a type is written as, after its arrays, type arguments and annotations.
pub(super) fn selected_name(node: Node) -> Option<Node> {
    let mut core = node;
    loop {
        core = match core.kind() {
            "annotated_type" => parts(core).into_iter().find(|part| !is_annotation(*part))?,
            "array_type" => core.child_by_field_name("element")?,
            "generic_type" => parts(core).into_iter().next()?,
            "scoped_type_identifier" => {
                return parts(core)
                    .into_iter()
                    .rev()
                    .find(|part| part.kind() == "type_identifier");
            }
            _ => return None,
        };
    }
}

/// `destinationIsOccupied`: a nullness annotation already stands on the name a move writes on, or on a qualifier
/// between it and the moving annotation. Annotations written before a type land on its innermost qualifier, so they
/// are read last.
fn inner(node: Node) -> Option<Node> {
    parts(node).into_iter().find(|part| !is_annotation(*part))
}

fn occupied(context: &Context, node: Node, moving: &Moving, landing: &[Node]) -> bool {
    let nullness = |annotations: &[Node]| -> Option<bool> {
        if annotations
            .iter()
            .any(|annotation| annotation.start_byte() == moving.start)
        {
            return Some(false);
        }
        annotations
            .iter()
            .any(|annotation| {
                Moving::of(context, *annotation)
                    .is_some_and(|written| is_nullness(context, *annotation, &written.written))
            })
            .then_some(true)
    };
    match node.kind() {
        "annotated_type" => {
            let mut leading: Vec<Node> = parts(node).into_iter().filter(|part| is_annotation(*part)).collect();
            leading.extend_from_slice(landing);
            inner(node).is_some_and(|core| occupied(context, core, moving, &leading))
        }
        "array_type" => node
            .child_by_field_name("element")
            .is_some_and(|element| occupied(context, element, moving, landing)),
        "generic_type" => inner(node).is_some_and(|base| occupied(context, base, moving, landing)),
        "scoped_type_identifier" => {
            let own: Vec<Node> = parts(node).into_iter().filter(|part| is_annotation(*part)).collect();
            if let Some(answer) = nullness(&own) {
                return answer;
            }
            inner(node).is_some_and(|qualifier| occupied(context, qualifier, moving, landing))
        }
        _ => nullness(landing).unwrap_or(false),
    }
}
