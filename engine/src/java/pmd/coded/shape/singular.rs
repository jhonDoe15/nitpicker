//! Private fields that every method writes before it reads them, so each could be a local variable.
use crate::java::pmd::coded::bestpractices::never_used;
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::hit_with;

const INVALIDATING: &[&str] = &[
    "lombok.Builder",
    "lombok.EqualsAndHashCode",
    "lombok.Getter",
    "lombok.Setter",
    "lombok.Data",
    "lombok.Value",
];
const IGNORED: &[&str] = &[
    "lombok.Setter",
    "lombok.Getter",
    "java.lang.Deprecated",
    "lombok.experimental.Delegate",
    "javafx.fxml.FXML",
];
const BODY_DECLARATIONS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "FieldDeclaration",
    "Initializer",
    "EnumConstant",
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
];

fn rank(visibility: &str) -> u8 {
    match visibility {
        "anonymous" => 0,
        "local" => 1,
        "private" => 2,
        "package" => 3,
        "protected" => 4,
        _ => 5,
    }
}

/// PMD `getEffectiveVisibility().isAtMost(V_PRIVATE)` and not final.
fn private_not_final(ctx: &Ctx, field: u32) -> bool {
    let narrowest = std::iter::once(field)
        .chain(
            ctx.ancestors(field)
                .filter(|at| TYPE_DECLARATIONS.contains(&ctx.name(*at))),
        )
        .map(|at| rank(&ctx.text(at, "Visibility")))
        .min();
    narrowest.is_some_and(|rank| rank <= 2) && !ctx.has_modifier(field, "final")
}

/// PMD `isThisFieldAccess` for a use of a field the owner declares: a plain name or `this.name`.
fn this_field_access(ctx: &Ctx, usage: u32) -> bool {
    match ctx.name(usage) {
        "VariableAccess" => true,
        "FieldAccess" => ctx
            .nth(usage, 0)
            .is_some_and(|on| ctx.is(on, "ThisExpression") && ctx.kids(on).is_empty()),
        _ => false,
    }
}

fn strictly_write(ctx: &Ctx, usage: u32) -> bool {
    ctx.parent(usage).is_some_and(|parent| {
        ctx.is(parent, "AssignmentExpression") && ctx.nth(parent, 0) == Some(usage) && !ctx.flag(parent, "Compound")
    })
}

/// The member a use sits in; field initializers and initializer blocks count as the type itself.
fn scope(ctx: &Ctx, owner: u32, usage: u32) -> Option<u32> {
    let found = ctx
        .ancestors(usage)
        .take_while(|at| *at != owner)
        .find(|at| BODY_DECLARATIONS.contains(&ctx.name(*at)));
    match found {
        Some(at) if matches!(ctx.name(at), "FieldDeclaration" | "Initializer") => Some(owner),
        other => other,
    }
}

fn singular(ctx: &Ctx, owner: u32, variable: u32) -> bool {
    if never_used(ctx, variable) {
        return false;
    }
    let fixed = ctx.flag(variable, "Static");
    let mut scopes: Vec<(Option<u32>, Vec<u32>)> = Vec::new();
    for &usage in ctx.usages().of_variable(variable) {
        if ctx.enclosing(usage, TYPE_DECLARATIONS) != Some(owner) || (!fixed && !this_field_access(ctx, usage)) {
            return false;
        }
        let enclosing = scope(ctx, owner, usage);
        let stop = enclosing.unwrap_or(owner);
        if ctx
            .ancestors(usage)
            .take_while(|at| *at != stop)
            .any(|at| ctx.is(at, "LambdaExpression"))
        {
            return false;
        }
        match scopes.iter_mut().find(|(key, _)| *key == enclosing) {
            Some((_, uses)) => uses.push(usage),
            None => scopes.push((enclosing, vec![usage])),
        }
    }
    let flow = ctx.flow();
    !scopes.iter().filter(|(key, _)| key.is_some()).any(|(_, uses)| {
        uses.iter().any(|usage| {
            !strictly_write(ctx, *usage) && flow.reaching.get(usage).is_some_and(|reaching| reaching.initial_field)
        })
    })
}

pub fn singular_field(ctx: &Ctx, out: &mut Vec<Hit>) {
    let ignored = ctx.property_list("ignoredAnnotations", IGNORED);
    let mut owners: Vec<u32> = TYPE_DECLARATIONS
        .iter()
        .flat_map(|name| ctx.all(name).iter().copied())
        .collect();
    owners.sort_unstable();
    for owner in owners {
        if INVALIDATING.iter().any(|name| ctx.annotation_present(owner, name)) {
            continue;
        }
        for field in ctx.declarations(owner, "FieldDeclaration") {
            if !private_not_final(ctx, field) || ignored.iter().any(|name| ctx.annotation_present(field, name)) {
                continue;
            }
            for declarator in ctx.kids_named(field, "VariableDeclarator") {
                let Some(variable) = ctx.kid(declarator, "VariableId") else {
                    continue;
                };
                if singular(ctx, owner, variable) {
                    out.push(hit_with(variable, &[&ctx.text(variable, "Name")]));
                }
            }
        }
    }
}
