//! JSpecifyUnrecognizedAnnotationLocation (NullAway 0.14.2, MIT licence, Copyright (c) 2026 Uber Technologies, Inc.):
//! a JSpecify `@Nullable` or `@NonNull` written where JSpecify gives it no meaning. The grammar's tree is read the way
//! javac builds it: an annotation before a type lands on its innermost part (the element of an array, the outermost
//! qualifier of a name), and an annotation in a declaration's modifiers stays with the declaration.
use super::super::Context;
use super::locations_fix::{self, Location, Moving, parts};
use crate::engine::source::{children, parent};
use tree_sitter::Node;

const CHECK: &str = "JSpecifyUnrecognizedAnnotationLocation";
const NULLNESS: [&str; 2] = ["org.jspecify.annotations.Nullable", "org.jspecify.annotations.NonNull"];
const PRIMITIVES: [&str; 4] = ["integral_type", "floating_point_type", "boolean_type", "void_type"];
const CLASSES: [&str; 5] = [
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

pub(super) fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "marker_annotation" | "annotation")
}

pub(super) fn is_nullness(context: &Context, at: Node, written: &str) -> bool {
    let written: String = locations_fix::without_comments(written)
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    let simple = written.rsplit('.').next().unwrap_or_default();
    matches!(simple, "Nullable" | "NonNull")
        && context
            .resolver
            .class_name(at, &written)
            .is_some_and(|name| NULLNESS.contains(&name.as_str()))
}

fn nullness_in<'t>(context: &Context, nodes: &[Node<'t>]) -> Vec<Moving<'t>> {
    nodes
        .iter()
        .filter(|node| is_annotation(**node))
        .filter_map(|node| Moving::of(context, *node))
        .filter(|moving| is_nullness(context, moving.scope, &moving.written))
        .collect()
}

pub fn unrecognized_annotation_location(context: &Context, node: Node) {
    if node.kind() == "catch_type" {
        for (written, _) in crate::java::grammar::catches::alternative_annotations(&context.file.text, node) {
            let group: Vec<Moving> = written
                .iter()
                .map(|written| Moving::written(context, node, written))
                .filter(|moving| is_nullness(context, node, &moving.written))
                .collect();
            report(context, node, &group, Location::ExceptionParameter, None);
        }
        return;
    }
    if !is_annotation(node) {
        return;
    }
    let Some(holder) = parent(node) else { return };
    let Some(moving) = Moving::of(context, node) else {
        return;
    };
    if !is_nullness(context, node, &moving.written) {
        return;
    }
    let Some((group, found)) = classify(context, node, holder) else {
        return;
    };
    let index = group.iter().position(|each| each.start == moving.start).unwrap_or(0);
    if let Some(each_variable) = per_variable(context, holder) {
        for (location, anchor) in each_variable.into_iter().flatten() {
            report_one(context, node, &group, index, location, anchor, 1);
        }
    } else if let Some((location, anchor)) = found {
        report_one(context, node, &group, index, location, anchor, declared_variables(node));
    }
}

/// javac gives each variable of `T a, b[];` its own type tree, built from the shared one and the variable's own
/// brackets, and shares the modifiers: an annotation there is read once per variable.
fn per_variable<'t>(context: &Context, holder: Node<'t>) -> Option<Vec<Found<'t>>> {
    let declaration = parent(holder).filter(|_| holder.kind() == "modifiers")?;
    if !matches!(
        declaration.kind(),
        "field_declaration" | "constant_declaration" | "local_variable_declaration"
    ) {
        return None;
    }
    let declarators: Vec<Node> = declaration
        .children_by_field_name("declarator", &mut declaration.walk())
        .collect();
    Some(
        declarators
            .iter()
            .map(|declarator| {
                declared(
                    context,
                    declaration,
                    declarator.child_by_field_name("dimensions").is_some(),
                )
            })
            .collect(),
    )
}

type Found<'t> = Option<(Location, Option<Node<'t>>)>;

fn classify<'t>(context: &Context, annotation: Node<'t>, holder: Node<'t>) -> Option<(Vec<Moving<'t>>, Found<'t>)> {
    match holder.kind() {
        "modifiers" => {
            let declaration = parent(holder)?;
            let mut all = children(holder);
            if declaration.kind() == "method_declaration" {
                all.extend(children(declaration));
            }
            let brackets = declaration.kind() == "enhanced_for_statement"
                && declaration.child_by_field_name("dimensions").is_some();
            Some((nullness_in(context, &all), declared(context, declaration, brackets)))
        }
        "method_declaration" | "receiver_parameter" => {
            let mut all = crate::java::helpers::modifiers(holder)
                .map(children)
                .unwrap_or_default();
            all.extend(children(holder));
            Some((nullness_in(context, &all), declared(context, holder, false)))
        }
        "annotated_type" => Some((nullness_in(context, &children(holder)), annotated(context, holder))),
        "scoped_type_identifier" => Some((
            nullness_in(context, &children(holder)),
            walk(context, holder, false, None, None),
        )),
        "wildcard" => {
            let question = children(holder).into_iter().find(|part| part.kind() == "?")?;
            if annotation.start_byte() > question.start_byte() {
                return None;
            }
            let leading: Vec<Node> = children(holder)
                .into_iter()
                .filter(|part| part.end_byte() <= question.start_byte())
                .collect();
            Some((
                nullness_in(context, &leading),
                walk(context, holder, false, None, Some((Location::Wildcard, holder))),
            ))
        }
        "type_parameter" => Some((
            nullness_in(context, &children(holder)),
            Some((Location::TypeParameter, Some(holder))),
        )),
        "dimensions" | "dimensions_expr" => dimensions(context, annotation, holder),
        "array_creation_expression" => {
            let element = holder.child_by_field_name("type")?;
            let found = if PRIMITIVES.contains(&element.kind()) {
                Some((Location::Primitive, Some(element)))
            } else {
                qualified(element).then_some((Location::OuterType, Some(element)))
            };
            Some((nullness_in(context, &children(holder)), found))
        }
        "object_creation_expression" => {
            let kind = holder.child_by_field_name("type");
            Some((
                nullness_in(context, &children(holder)),
                Some((Location::ObjectCreation, kind)),
            ))
        }
        _ => None,
    }
}

/// The location of an annotation in a declaration's modifiers, read off the declared type as javac leaves it there.
fn declared<'t>(context: &Context, declaration: Node<'t>, brackets: bool) -> Found<'t> {
    let kind = declaration.kind();
    if unmodelled(context, declaration) {
        context.hand_back(CHECK, declaration);
        return None;
    }
    let (typed, location, on_array) = match kind {
        _ if CLASSES.contains(&kind) => return Some((Location::ClassDeclaration, None)),
        "constructor_declaration" | "compact_constructor_declaration" => {
            return Some((Location::ConstructorResult, None));
        }
        "enum_constant" => return Some((Location::EnumConstant, None)),
        "method_declaration" | "field_declaration" | "constant_declaration" => {
            (declaration.child_by_field_name("type"), None, false)
        }
        "annotation_type_element_declaration" => (
            declaration.child_by_field_name("type"),
            Some(Location::AnnotationMember),
            false,
        ),
        "local_variable_declaration" | "resource" | "enhanced_for_statement" => (
            declaration.child_by_field_name("type"),
            Some(Location::LocalVariable),
            false,
        ),
        "formal_parameter" => (
            declaration.child_by_field_name("type"),
            receiver(context, declaration).then_some(Location::Receiver),
            false,
        ),
        "receiver_parameter" => (
            parts(declaration)
                .into_iter()
                .find(|part| !is_annotation(*part) && part.kind() != "this"),
            Some(Location::Receiver),
            false,
        ),
        "spread_parameter" => (spread_type(declaration), None, true),
        "catch_formal_parameter" => return Some((Location::ExceptionParameter, None)),
        _ => return None,
    };
    let Some(typed) = typed else {
        return location.map(|location| (location, None));
    };
    let mut root = typed;
    let mut on_array = on_array || brackets;
    loop {
        match root.kind() {
            "annotated_type" => root = parts(root).into_iter().find(|part| !is_annotation(*part))?,
            "array_type" => {
                root = root.child_by_field_name("element")?;
                on_array = true;
            }
            _ => break,
        }
    }
    if PRIMITIVES.contains(&root.kind()) {
        return Some((Location::Primitive, Some(typed)));
    }
    if on_array && location.is_none_or(|location| !location.covers_nested()) {
        return qualified(root).then_some((Location::OuterType, Some(typed)));
    }
    if let Some(location) = location {
        return Some((location, Some(typed)));
    }
    qualified(root).then_some((Location::OuterType, Some(typed)))
}

fn spread_type(parameter: Node) -> Option<Node> {
    parts(parameter)
        .into_iter()
        .find(|part| !is_annotation(*part) && part.kind() != "modifiers")
}

/// Shapes whose javac tree the grammar does not show: the element type javac writes for `var` in a for-each, and a
/// qualified variable arity type with annotations before `...`, whose name javac reads up to those annotations.
fn unmodelled(context: &Context, declaration: Node) -> bool {
    match declaration.kind() {
        "enhanced_for_statement" => declaration
            .child_by_field_name("type")
            .is_some_and(|kind| context.text(kind) == "var"),
        "spread_parameter" => {
            let dots = children(declaration).into_iter().find(|part| part.kind() == "...");
            match (spread_type(declaration), dots) {
                (Some(kind), Some(dots)) => {
                    qualified(kind) && context.file.text[kind.end_byte()..dots.start_byte()].contains('@')
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether a type is written as a qualified name, `Outer.Inner`: in code that compiles, an annotation before it can
/// only land on an enclosing class.
pub(super) fn qualified(node: Node) -> bool {
    locations_fix::selected_name(node).is_some()
}

/// An annotation written before a type: javac puts it on the type's innermost part.
fn annotated<'t>(context: &Context, node: Node<'t>) -> Found<'t> {
    if parent(node).is_some_and(|holder| {
        holder.kind() == "method_reference" && parts(holder).first().is_some_and(|first| first.id() == node.id())
    }) {
        return Some((Location::MethodReference, None));
    }
    let mut core = parts(node).into_iter().find(|part| !is_annotation(*part))?;
    let mut below = false;
    while core.kind() == "array_type" {
        core = core.child_by_field_name("element")?;
        below = true;
    }
    if PRIMITIVES.contains(&core.kind()) {
        return walk(context, node, below, None, Some((Location::Primitive, core)));
    }
    let base = if core.kind() == "generic_type" {
        parts(core).into_iter().next()?
    } else {
        core
    };
    let anchor = (base.kind() == "scoped_type_identifier").then_some(base);
    walk(context, node, below, anchor, None)
}

fn dimensions<'t>(context: &Context, annotation: Node<'t>, holder: Node<'t>) -> Option<(Vec<Moving<'t>>, Found<'t>)> {
    let owner = parent(holder)?;
    let groups = bracket_groups(holder);
    let index = groups
        .iter()
        .position(|group| group.iter().any(|part| part.start_byte() == annotation.start_byte()))?;
    let group = nullness_in(context, &groups[index]);
    match owner.kind() {
        "array_type" => Some((group, walk(context, owner, index > 0, None, None))),
        "array_creation_expression" => {
            let first = children(owner)
                .into_iter()
                .find(|part| matches!(part.kind(), "dimensions" | "dimensions_expr"))?;
            let found = (first.id() == holder.id() && index == 0).then_some((Location::ArrayCreation, None));
            Some((group, found))
        }
        _ => {
            context.hand_back(CHECK, annotation);
            None
        }
    }
}

/// The annotations of a dimensions node, grouped by the bracket they stand before.
fn bracket_groups(dimensions: Node) -> Vec<Vec<Node>> {
    let mut groups = Vec::new();
    let mut current = Vec::new();
    for part in children(dimensions) {
        if is_annotation(part) {
            current.push(part);
        } else if part.kind() == "[" {
            groups.push(std::mem::take(&mut current));
        }
    }
    groups
}

/// NullAway's walk out from an annotated type to the declaration or expression it belongs to.
fn walk<'t>(
    context: &Context,
    start: Node<'t>,
    mut below: bool,
    mut anchor: Option<Node<'t>>,
    itself: Option<(Location, Node<'t>)>,
) -> Found<'t> {
    let mut child = start;
    while let Some(holder) = parent(child) {
        match holder.kind() {
            "type_arguments" | "wildcard" | "type_bound" | "type_parameter" => below = true,
            "array_type" => {
                below |= holder
                    .child_by_field_name("element")
                    .is_some_and(|element| element.id() == child.id())
            }
            "scoped_type_identifier" => {
                let qualifier = parts(holder).into_iter().find(|part| !is_annotation(*part));
                if !below && qualifier.is_some_and(|qualifier| qualifier.id() == child.id()) {
                    anchor = Some(holder);
                }
            }
            "generic_type" | "annotated_type" | "catch_type" => {}
            _ => {
                let enclosing = enclosing(context, holder, child);
                let primitive = itself.is_some_and(|(location, _)| location == Location::Primitive);
                if let Some(location) = enclosing.filter(|location| !primitive && (location.covers_nested() || !below))
                {
                    return Some((location, None));
                }
                break;
            }
        }
        child = holder;
    }
    if anchor.is_some() {
        return Some((Location::OuterType, anchor));
    }
    itself.map(|(location, node)| (location, Some(node)))
}

fn is_field(holder: Node, field: &str, child: Node) -> bool {
    holder
        .children_by_field_name(field, &mut holder.walk())
        .any(|node| node.id() == child.id())
}

/// The unrecognized location of a construct's root type, `None` where JSpecify recognizes it.
/// A receiver parameter, which the grammar reads as a parameter named `this` (or `Outer.this`).
fn receiver(context: &Context, parameter: Node) -> bool {
    parameter.child_by_field_name("name").is_some_and(|name| {
        let text = context.text(name);
        text == "this" || text.ends_with(".this")
    })
}

fn enclosing(context: &Context, construct: Node, child: Node) -> Option<Location> {
    let typed = is_field(construct, "type", child);
    match construct.kind() {
        "local_variable_declaration" | "resource" | "enhanced_for_statement" if typed => Some(Location::LocalVariable),
        "formal_parameter" if typed => receiver(context, construct).then_some(Location::Receiver),
        "receiver_parameter" => Some(Location::Receiver),
        "catch_formal_parameter" => Some(Location::ExceptionParameter),
        "annotation_type_element_declaration" if typed => Some(Location::AnnotationMember),
        "throws" => Some(Location::Thrown),
        "superclass" => Some(Location::Supertype),
        "type_list" => parent(construct)
            .filter(|owner| matches!(owner.kind(), "super_interfaces" | "extends_interfaces"))
            .map(|_| Location::Supertype),
        "cast_expression" if typed => Some(Location::Cast),
        "instanceof_expression" if is_field(construct, "right", child) => {
            Some(if construct.child_by_field_name("name").is_some() {
                Location::Pattern
            } else {
                Location::InstanceOf
            })
        }
        "type_pattern" | "record_pattern_component" => Some(Location::Pattern),
        "object_creation_expression" if typed => Some(Location::ObjectCreation),
        "method_reference" => parts(construct)
            .first()
            .filter(|first| first.id() == child.id())
            .map(|_| Location::MethodReference),
        _ => None,
    }
}

fn report(context: &Context, matched: Node, group: &[Moving], location: Location, anchor: Option<Node>) {
    for index in 0..group.len() {
        report_one(context, matched, group, index, location, anchor, 1);
    }
}

fn report_one(
    context: &Context,
    matched: Node,
    group: &[Moving],
    index: usize,
    location: Location,
    anchor: Option<Node>,
    times: usize,
) {
    let moving = &group[index];
    let message = format!(
        "A nullness annotation {} has no meaning under JSpecify.",
        location.phrase()
    );
    let fix = locations_fix::fix(context, moving, location, anchor, group.len());
    for _ in 0..times {
        context.report_fixed(CHECK, matched, moving.start, &message, &[fix.clone()]);
    }
}

/// javac gives each variable of `T a, b;` the same modifiers and type tree, and Error Prone visits them once per
/// variable.
fn declared_variables(node: Node) -> usize {
    let mut child = node;
    while let Some(holder) = parent(child) {
        if matches!(
            holder.kind(),
            "field_declaration" | "constant_declaration" | "local_variable_declaration"
        ) {
            if child.kind() == "variable_declarator" {
                return 1;
            }
            return holder
                .children_by_field_name("declarator", &mut holder.walk())
                .count()
                .max(1);
        }
        child = holder;
    }
    1
}
