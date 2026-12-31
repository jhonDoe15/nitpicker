//! Private fields that are written once, by the declaration or by every constructor, so each could be `final`.
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::flow::{self, Entry, Flow};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::suppressions::unused::visibility_rank;

const LOMBOK_CLASSES: &[&str] = &["lombok.Builder", "lombok.Data", "lombok.Setter", "lombok.Value"];
const LOMBOK_SETTER: &str = "lombok.Setter";
const MOVABLE: &[&str] = &["volatile", "static", "final"];

/// PMD's `getEffectiveVisibility().isAtMost(V_PRIVATE)`.
fn at_most_private(ctx: &Ctx, field: u32) -> bool {
    let types = ctx
        .ancestors(field)
        .filter(|at| TYPE_DECLARATIONS.contains(&ctx.name(*at)));
    std::iter::once(field)
        .chain(types)
        .any(|at| visibility_rank(&ctx.text(at, "Visibility")) <= visibility_rank("private"))
}

fn written_in_constructor(ctx: &Ctx, owner: u32, write: u32) -> bool {
    let around = ctx.ancestors(write).find(|at| {
        let name = ctx.name(*at);
        matches!(name, "LambdaExpression" | "ConstructorDeclaration") || TYPE_DECLARATIONS.contains(&name)
    });
    around.is_some_and(|at| ctx.is(at, "ConstructorDeclaration") && ctx.enclosing_type(at) == Some(owner))
}

/// The assignments that overwrite the one with this number.
fn killers(flow: &Flow, entry: u32) -> impl Iterator<Item = (u32, &Entry)> {
    let found = flow.killers.get(&entry).map_or_default(Vec::as_slice);
    found.iter().map(|killer| (*killer, &flow.entries[*killer as usize]))
}

/// Whether every constructor assigns the field exactly once on all its paths.
fn assigned_once(ctx: &Ctx, variable: u32) -> bool {
    let flow = ctx.flow();
    let first = flow::initializer(ctx, variable).unwrap_or(variable);
    let definition = flow
        .entries
        .iter()
        .position(|entry| entry.node == variable && entry.rhs == first && entry.unbound.is_none());
    let Some(definition) = definition else { return true };
    let is_open = |(id, killer): (u32, &Entry)| {
        let reaches_end = killer.unbound.is_some() && TYPE_DECLARATIONS.contains(&ctx.name(killer.rhs));
        reaches_end || killers(flow, id).any(|(_, next)| next.unbound.is_none())
    };
    !killers(flow, definition as u32).any(is_open)
}

fn could_be_final(ctx: &Ctx, owner: u32, variable: u32) -> bool {
    let usages = ctx.usages().of_variable(variable).iter().copied();
    let writes: Vec<u32> = usages
        .filter(|usage| ctx.text(*usage, "AccessType") == "WRITE")
        .collect();
    if writes.is_empty() {
        return flow::initializer(ctx, variable).is_some();
    }
    writes.iter().all(|write| written_in_constructor(ctx, owner, *write)) && assigned_once(ctx, variable)
}

pub fn immutable_field(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &field in ctx.all("FieldDeclaration") {
        let Some(owner) = ctx.enclosing_type(field) else {
            continue;
        };
        let is_candidate = at_most_private(ctx, field)
            && !MOVABLE.iter().any(|modifier| ctx.has_modifier(field, modifier))
            && !LOMBOK_CLASSES.iter().any(|name| ctx.annotation_present(owner, name))
            && !ctx.annotation_present(field, LOMBOK_SETTER);
        if !is_candidate {
            continue;
        }
        let variables = ctx.declared_variables(field);
        let immutable = variables.filter(|variable| could_be_final(ctx, owner, *variable));
        out.extend(immutable.map(|variable| hit_with(variable, &[&ctx.text(variable, "Name")])));
    }
}
