//! PMD's `CyclomaticComplexityRule` and the `CycloVisitor` it counts with.
use super::{Limit, executable_hit, executables, has_option, limit, operations, sums, types};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::naming::printable_kind;

const METHOD: Limit = ("methodReportLevel", 10);
const CLASS: Limit = ("classReportLevel", 80);
pub const LIMITS: &[Limit] = &[METHOD, CLASS];
pub const OPTIONS: (&str, &[&str]) = ("cycloOptions", &["ignoreBooleanPaths", "considerAssert"]);

pub fn cyclomatic_complexity(ctx: &Ctx, out: &mut Vec<Hit>) {
    let complexity = complexities(ctx);
    let level = limit(ctx, METHOD);
    for executable in executables(ctx) {
        let own = complexity[executable as usize];
        if own >= level {
            out.push(executable_hit(ctx, executable, &["", &own.to_string()]));
        }
    }
    let level = limit(ctx, CLASS);
    let classes = types(ctx)
        .into_iter()
        .filter(|declaration| !ctx.flag(*declaration, "Interface"));
    out.extend(classes.filter_map(|declaration| class_hit(ctx, &complexity, (declaration, level))));
}

fn class_hit(ctx: &Ctx, complexity: &[i64], (declaration, level): (u32, i64)) -> Option<Hit> {
    let each = operations(ctx, declaration)
        .into_iter()
        .map(|operation| complexity[operation as usize]);
    let each: Vec<i64> = each.collect();
    let total: i64 = each.iter().sum();
    if total < level {
        return None;
    }
    let highest = each.into_iter().max().unwrap_or(0);
    let shown = format!("{total} (highest {highest})");
    let name = ctx.text(declaration, "SimpleName");
    Some(hit_with(
        declaration,
        &[printable_kind(ctx, declaration), &name, " total", &shown],
    ))
}

/// The complexity of every method and constructor, at its node.
fn complexities(ctx: &Ctx) -> Vec<i64> {
    let booleans = (!has_option(ctx, OPTIONS, "ignoreBooleanPaths")).then(|| boolean_paths(ctx));
    let paths = |condition: Option<u32>| match (&booleans, condition) {
        (Some(booleans), Some(condition)) => booleans[condition as usize],
        _ => 0,
    };
    let asserts = has_option(ctx, OPTIONS, "considerAssert");
    let own = |node: u32| match ctx.name(node) {
        "SwitchStatement" | "SwitchExpression" => paths(ctx.nth(node, 0)) + labels(ctx, node, booleans.is_some()),
        "ConditionalExpression" | "WhileStatement" | "IfStatement" => 1 + paths(ctx.nth(node, 0)),
        "ForStatement" => 1 + paths(ctx.kids(node).iter().copied().find(|kid| ctx.is_expression(*kid))),
        "DoStatement" => 1 + paths(ctx.nth(node, 1)),
        "ForeachStatement" | "MethodDeclaration" | "ConstructorDeclaration" | "CatchClause" | "ThrowStatement" => 1,
        "AssertStatement" if asserts => 2 + paths(ctx.nth(node, 0)),
        _ => 0,
    };
    sums(ctx, own, |node| ctx.boundary(node))
}

fn labels(ctx: &Ctx, switch: u32, counts_alternatives: bool) -> i64 {
    let branches = ctx.kids(switch).iter().copied();
    branches
        .filter(|branch| ctx.kid(*branch, "SwitchLabel").is_some() && !ctx.flag(*branch, "Default"))
        .map(|branch| {
            if counts_alternatives {
                alternatives(ctx, branch)
            } else {
                i64::from(ctx.is(branch, "SwitchFallthroughBranch") && ctx.kids(branch).len() > 1)
            }
        })
        .sum()
}

/// PMD's `JavaAstUtils.numAlternatives`: a pattern counts for nothing.
pub fn alternatives(ctx: &Ctx, branch: u32) -> i64 {
    if ctx.flag(branch, "Default") {
        return 1;
    }
    let label = ctx.kid(branch, "SwitchLabel");
    label.map_or(0, |label| {
        ctx.kids(label).iter().filter(|kid| ctx.is_expression(**kid)).count() as i64
    })
}

/// PMD's `JavaAstUtils.isConditional`: `&&` and `||`.
pub fn is_boolean_operator(ctx: &Ctx, node: u32) -> bool {
    ctx.is_infix_with(node, &["&&", "||"])
}

/// PMD's `booleanExpressionComplexity` of every node.
fn boolean_paths(ctx: &Ctx) -> Vec<i64> {
    let operators = sums(
        ctx,
        |node| i64::from(is_boolean_operator(ctx, node)),
        |node| ctx.boundary(node),
    );
    let mut paths = operators;
    for &conditional in ctx.all("ConditionalExpression").iter().rev() {
        let parts = ctx.kids(conditional).iter();
        paths[conditional as usize] = 2 + parts.map(|part| paths[*part as usize]).sum::<i64>();
    }
    paths
}
