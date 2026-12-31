//! Port of PMD's `LawOfDemeter`: getters and fields used on values that a method got from another object. Every
//! expression has a degree: 0 is `this`, 1 what a method may use, and each getter adds one.
mod degree;
mod related;

use super::Port;
use super::ctx::{Ctx, Hit};
use super::hit;
use super::lambdas::printer::pretty;
use super::properties::limit;
use degree::Degrees;

pub const TRUST_RADIUS: (&str, i64) = ("trustRadius", 1);

pub fn port(class: &str) -> Option<Port> {
    (class == "LawOfDemeterRule").then_some(law_of_demeter as Port)
}

fn escapes(ctx: &Ctx, expression: u32) -> bool {
    let holder = ctx.parent(expression).map(|parent| ctx.name(parent));
    matches!(holder, Some("ArgumentList" | "ReturnStatement" | "ThrowStatement"))
}

fn is_used_as_getter(ctx: &Ctx, expression: u32) -> bool {
    let is_statement = |parent| ctx.is(parent, "ExpressionStatement");
    !escapes(ctx, expression) && !ctx.parent(expression).is_some_and(is_statement)
}

/// Whether no use of a variable leaves the method, so that the place that fills it is the one to report.
fn is_allowed_store(ctx: &Ctx, variable: Option<u32>) -> bool {
    let stays = |variable: u32| {
        ctx.usages()
            .of_variable(variable)
            .iter()
            .all(|usage| !escapes(ctx, *usage))
    };
    variable.is_some_and(stays)
}

fn is_reported(degrees: &mut Degrees, access: u32, qualifier: u32) -> bool {
    let ctx = degrees.ctx;
    let wanted = limit(ctx, TRUST_RADIUS) + 1;
    if degrees.of(Some(access)) == wanted && is_used_as_getter(ctx, access) {
        let declarator = ctx
            .parent(access)
            .filter(|parent| ctx.is(*parent, "VariableDeclarator"));
        return declarator.is_none_or(|declarator| is_allowed_store(ctx, ctx.kid(declarator, "VariableId")));
    }
    ctx.is(qualifier, "VariableAccess")
        && degrees.of(Some(qualifier)) == wanted
        && ctx.resolves(qualifier)
        && !is_allowed_store(ctx, ctx.usages().declaration(qualifier))
}

pub fn law_of_demeter(ctx: &Ctx, out: &mut Vec<Hit>) {
    let mut degrees = Degrees::new(ctx);
    for access in ctx.all_of(&["MethodCall", "FieldAccess"]) {
        let Some(qualifier) = ctx.qualifier(access) else {
            continue;
        };
        if !is_reported(&mut degrees, access, qualifier) {
            continue;
        }
        let (what, name) = if ctx.is(access, "MethodCall") {
            ("Call to", ctx.method_name(access))
        } else {
            ("Access to field", ctx.text(access, "Name"))
        };
        let degree = degrees.of(Some(qualifier)).to_string();
        out.push(Hit {
            args: vec![name, pretty(ctx, qualifier), degree],
            message: Some(format!("{what} `{{0}}` on foreign value `{{1}}` (degree {{2}})")),
            ..hit(access)
        });
    }
}
