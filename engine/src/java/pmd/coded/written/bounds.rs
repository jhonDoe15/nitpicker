//! The type parameters of declarations with their bounds.
use super::super::ctx::{Ctx, TYPE_DECLARATIONS};
use super::super::message::{TypePrinter, written_type};
use super::Shown;
use super::build::Build;
use super::write::write;
use crate::java::types::model::OBJECT;

/// The type parameters a declaration writes, with their bounds as written; `None` for an `Object` bound.
pub fn written_parameters(ctx: &Ctx, owner: u32) -> Vec<(String, Option<String>)> {
    let mut found = Vec::new();
    for parameter in parameters(ctx, owner) {
        let members = bound_members(ctx, parameter);
        let written = members.iter().map(|member| {
            let mut text = String::new();
            written_type(ctx, *member, &mut text);
            text
        });
        let bound = written.collect::<Vec<_>>().join(" & ");
        let is_told = !members.is_empty() && bound != "Object";
        found.push((ctx.text(parameter, "Name"), is_told.then_some(bound)));
    }
    found
}

fn parameters(ctx: &Ctx, owner: u32) -> Vec<u32> {
    ctx.kid(owner, "TypeParameters")
        .map_or_default(|list| ctx.kids_named(list, "TypeParameter").collect())
}

/// The types that the written bound of a type parameter names; none without a bound.
fn bound_members(ctx: &Ctx, parameter: u32) -> Vec<u32> {
    let mut written = ctx.kids(parameter).iter().copied();
    match written.find(|kid| ctx.name(*kid) != "Annotation") {
        Some(kind) if ctx.is(kind, "IntersectionType") => narrowest(ctx, ctx.kids(kind)),
        Some(kind) => vec![kind],
        None => Vec::new(),
    }
}

/// The members of an intersection that no other member is a subtype of, as PMD's greatest lower bound keeps them.
fn narrowest(ctx: &Ctx, members: &[u32]) -> Vec<u32> {
    let index = ctx.machine.resolver.index;
    let names: Vec<Option<String>> = members
        .iter()
        .map(|member| ctx.type_of(*member).map(|kind| kind.erased().name()))
        .collect();
    members
        .iter()
        .enumerate()
        .filter(|(at, _)| {
            let Some(name) = &names[*at] else { return true };
            !names.iter().enumerate().any(|(other, below)| {
                other != *at
                    && below
                        .as_ref()
                        .is_some_and(|below| below != name && index.is_subtype(below, name))
            })
        })
        .map(|(_, member)| *member)
        .collect()
}

fn source_owner(ctx: &Ctx, declaring: &str) -> Option<u32> {
    TYPE_DECLARATIONS
        .iter()
        .flat_map(|name| ctx.all(name).iter().copied())
        .find(|owner| ctx.class_name(*owner).as_deref() == Some(declaring))
}

/// Bounds of a declaration's type parameters from their types, with names as the printer writes them.
fn typed_parameters(ctx: &Ctx, printer: &mut TypePrinter, owner: u32) -> Option<Vec<(String, Option<String>)>> {
    let mut out = Vec::new();
    for parameter in parameters(ctx, owner) {
        let mut shown = Vec::new();
        for member in bound_members(ctx, parameter) {
            shown.extend(written_bound(ctx, printer, member)?);
        }
        out.push((
            ctx.text(parameter, "Name"),
            (!shown.is_empty()).then(|| shown.join(" & ")),
        ));
    }
    Some(out)
}

/// A bound written in the source as the printer writes it, wildcards kept; `None` for `Object`.
fn written_bound(ctx: &Ctx, printer: &mut TypePrinter, member: u32) -> Option<Option<String>> {
    let build = Build {
        ctx,
        printer: &TypePrinter::new(printer.index, printer.qualify),
        leftmost: u32::MAX,
        given: Vec::new(),
    };
    let Some(shown) = build.node(member) else {
        return Some(printer.bound(&ctx.symbolic_type(member)?));
    };
    if matches!(&shown, Shown::Class(class) if class.name == OBJECT) {
        return Some(None);
    }
    let saved = printer.bounds.replace(false);
    let out = write(ctx, printer, &shown);
    printer.bounds = saved;
    Some(Some(out))
}

/// The type parameters of a class with their bounds as PMD writes them: from the source when the file declares it.
pub fn class_bounds(ctx: &Ctx, printer: &mut TypePrinter, declaring: &str) -> Vec<(String, Option<String>)> {
    if let Some(owner) = source_owner(ctx, declaring) {
        let typed = if printer.qualify {
            typed_parameters(ctx, printer, owner)
        } else {
            None
        };
        return typed.unwrap_or_else(|| written_parameters(ctx, owner));
    }
    let info = ctx.machine.resolver.index.get(declaring);
    let parameters = info.map_or_default(|info| info.type_parameters.clone());
    let written = info.map_or_default(|info| info.written_bounds.clone());
    parameters
        .iter()
        .enumerate()
        .map(|(at, (name, erased))| (name.clone(), printer.bound(written.get(at).unwrap_or(erased))))
        .collect()
}
