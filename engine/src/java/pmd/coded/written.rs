//! A type written in the source, as PMD's `TypesFromAst` builds it and `TypePrettyPrint` writes it: type annotations
//! where PMD attaches them, raw types, and the enclosing types of inner classes, written or implicit.
mod bounds;
mod build;
mod write;

pub use bounds::{class_bounds, written_parameters};

use super::ctx::Ctx;
use super::message::{TypePrinter, written_type};
use crate::java::effects::jdk::string_hash;
use build::Build;
use write::write;

/// A class with its type arguments. A raw one has none written; a declared one shows the variables of its declaration.
#[derive(Clone)]
struct ShownClass {
    name: String,
    enclosing: Option<Box<Shown>>,
    arguments: Vec<Shown>,
    raw: bool,
    declared: bool,
    marks: Vec<Mark>,
}

#[derive(Clone)]
enum Shown {
    Class(ShownClass),
    Variable(String, Vec<Mark>),
    Primitive(String, Vec<Mark>),
    Array(Box<Shown>, Vec<Mark>, bool),
    Wildcard(Option<(bool, Box<Shown>)>, Vec<Mark>),
    Unresolved(Option<Box<Shown>>, String, Vec<Shown>, Vec<Mark>),
}

/// A type annotation: PMD keeps them in a hash set keyed by the binary name, which iterates by ascending hash.
#[derive(Clone)]
struct Mark {
    hash: i32,
    binary: String,
    simple: String,
}

fn binary_name(ctx: &Ctx, name: &str) -> String {
    let parts: Vec<&str> = name.split('.').collect();
    let index = ctx.machine.resolver.index;
    let top = (1..=parts.len()).find(|at| index.get(&parts[..*at].join(".")).is_some());
    match top {
        Some(at) => [parts[..at].join(".")]
            .into_iter()
            .chain(parts[at..].iter().map(ToString::to_string))
            .collect::<Vec<_>>()
            .join("$"),
        None => name.to_string(),
    }
}

fn mark(ctx: &Ctx, annotation: u32) -> Mark {
    let written = || {
        ctx.kid(annotation, "ClassType").map(|kind| {
            let mut text = String::new();
            written_type(ctx, kind, &mut text);
            text
        })
    };
    let name = ctx
        .type_of(annotation)
        .map(|kind| kind.erased().name())
        .or_else(written)
        .unwrap_or_default();
    let binary = binary_name(ctx, &name);
    Mark {
        hash: string_hash(&binary),
        binary,
        simple: ctx.text(annotation, "SimpleName"),
    }
}

/// Whether a declaration annotation also applies to the type: PMD `annotationAppliesTo(TYPE_USE)`.
pub fn on_type(ctx: &Ctx, annotation: u32) -> bool {
    let name = ctx.type_of(annotation).map(|kind| kind.erased().name());
    let target = crate::java::types::model::target::bit("TYPE_USE");
    name.and_then(|name| ctx.machine.resolver.index.get(&name))
        .is_some_and(|info| info.targets.is_none_or(|targets| targets & target != 0))
}

/// A declared variable: the field or formal parameter that holds it, its written type, and its `VariableId`.
pub struct Declared {
    pub holder: u32,
    pub kind: u32,
    pub variable: Option<u32>,
}

/// The innermost element or outermost qualifier of a written type, where the declaration's own annotations go.
fn leftmost(ctx: &Ctx, kind: u32) -> u32 {
    let inside = |at: &u32| match ctx.name(*at) {
        "ArrayType" => ctx.nth(*at, 0),
        "ClassType" => ctx.kid(*at, "ClassType"),
        _ => None,
    };
    std::iter::successors(Some(kind), inside).last().unwrap_or(kind)
}

fn build_declared(ctx: &Ctx, printer: &TypePrinter, declared: &Declared) -> Option<Shown> {
    let modifiers = ctx.kid(declared.holder, "ModifierList");
    let given = modifiers.map_or_default(|list| {
        ctx.kids_named(list, "Annotation")
            .filter(|annotation| on_type(ctx, *annotation))
            .map(|annotation| mark(ctx, annotation))
            .collect()
    });
    let build = Build {
        ctx,
        printer: &TypePrinter::new(printer.index, printer.qualify),
        leftmost: leftmost(ctx, declared.kind),
        given,
    };
    let extra = declared
        .variable
        .and_then(|variable| ctx.kid(variable, "ArrayDimensions"))
        .map_or_default(|dims| ctx.kids(dims).to_vec());
    let marked = !ctx.is(declared.holder, "FormalParameter");
    build.node(declared.kind).map(|shown| build.wrap(shown, &extra, marked))
}

/// The type of a declared variable as PMD prints it: the declaration's own annotations that apply to types go on the
/// leftmost part of the type, extra dimensions of the variable outside. Nothing when a part of the type is not known.
pub fn declared_text(ctx: &Ctx, printer: &mut TypePrinter, declared: &Declared) -> Option<String> {
    let shown = build_declared(ctx, printer, declared)?;
    Some(write(ctx, printer, &shown))
}

/// The component type of a declared varargs parameter as PMD prints it: the outermost varargs array dimension
/// and its own annotations removed, component annotations and type variables kept.
pub fn varargs_component_text(ctx: &Ctx, printer: &mut TypePrinter, declared: &Declared) -> Option<String> {
    let Some(Shown::Array(component, _, true)) = build_declared(ctx, printer, declared) else {
        return None;
    };
    Some(write(ctx, printer, &component))
}
