//! Imports from packages that a ruleset keeps for the code inside them.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;

/// Whether the second package is the first one or below it.
fn holds(outer: &str, inner: &str) -> bool {
    inner
        .strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The first package that a ruleset closes to the code of `own` and that holds the imported one.
fn closed<'r>(restricted: &'r [String], own: &str, package: &str) -> Option<&'r String> {
    let first = restricted.iter().find(|outer| holds(outer, package));
    first.filter(|outer| !holds(outer, own))
}

pub fn loose_package_coupling(ctx: &Ctx, out: &mut Vec<Hit>) {
    let mut restricted = ctx.property_list("packages", &[]);
    restricted.sort_unstable_by(|one, other| other.cmp(one));
    let allowed = ctx.property_list("classes", &[]);
    let declaration = ctx.all("PackageDeclaration").first();
    let own = declaration.map_or_default(|declaration| ctx.text(*declaration, "Name"));
    for &import in ctx.all("ImportDeclaration") {
        let name = ctx.text(import, "ImportedName");
        if !ctx.flag(import, "ImportOnDemand") && allowed.contains(&name) {
            continue;
        }
        if let Some(outer) = closed(&restricted, &own, &ctx.text(import, "PackageName")) {
            out.push(hit_with(import, &[&name, outer]));
        }
    }
}
