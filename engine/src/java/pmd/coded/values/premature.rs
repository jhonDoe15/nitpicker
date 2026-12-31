//! Local variables declared before a statement that may leave the method without reading them.
use crate::java::pmd::coded::bestpractices::never_used;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::design::paths::{Symbol, getter_call, local, symbol};
use crate::java::pmd::coded::flow::{initializer, pure};
use crate::java::pmd::coded::hit_with;

const CLOCKS: &[&str] = &["java.lang.System#nanoTime()", "java.lang.System#currentTimeMillis()"];
const PURE_METHODS: &[&str] = &[
    "_#toString()",
    "_#hashCode()",
    "_#equals(java.lang.Object)",
    "java.lang.String#_(_*)",
    "java.util.stream.Stream#_(_*)",
    "java.util.Collection#size()",
    "java.util.List#get(int)",
    "java.util.Map#get(_)",
    "java.lang.Iterable#iterator()",
    "java.lang.Comparable#compareTo(_)",
];

/// The node and what is below it as PMD's `descendantsOrSelf()` sees it.
fn node_and_below(ctx: &Ctx, node: u32) -> impl Iterator<Item = u32> {
    std::iter::once(node).chain(ctx.descendants(node))
}

fn is_reference(ctx: &Ctx, node: u32) -> bool {
    matches!(ctx.name(node), "VariableAccess" | "FieldAccess")
}

/// Whether assigning to this expression changes one of the variables, or something that is no local variable.
fn changes(ctx: &Ctx, assigned: u32, watched: &[Symbol]) -> bool {
    let is_watched =
        || is_reference(ctx, assigned) && symbol(ctx, assigned).is_some_and(|found| watched.contains(&found));
    ctx.is(assigned, "ArrayAccess") || !local(ctx, assigned) || is_watched()
}

/// PMD's `hasSideEffectNonRecursive`.
fn acts(ctx: &Ctx, node: u32, watched: &[Symbol]) -> bool {
    let changes_first = || ctx.nth(node, 0).is_some_and(|assigned| changes(ctx, assigned, watched));
    let is_seen = || !ctx.ancestors(node).any(|at| ctx.is(at, "ThrowStatement"));
    match ctx.name(node) {
        "AssignmentExpression" => changes_first(),
        "UnaryExpression" => !pure(ctx, node) && changes_first(),
        "ConstructorCall" => is_seen(),
        "MethodCall" => {
            is_seen() && !getter_call(ctx, node) && !PURE_METHODS.iter().any(|method| ctx.matches_sig(node, method))
        }
        _ => false,
    }
}

/// PMD's `JavaRuleUtil.hasSideEffect`.
fn has_side_effect(ctx: &Ctx, node: u32, watched: &[Symbol]) -> bool {
    node_and_below(ctx, node).any(|at| acts(ctx, at, watched))
}

fn reads(ctx: &Ctx, statement: u32, variable: u32) -> bool {
    let is_read = |at: u32| ctx.is(at, "VariableAccess") && ctx.usages().declaration(at) == Some(variable);
    ctx.below(statement).any(is_read)
}

fn may_leave(ctx: &Ctx, statement: u32) -> bool {
    let leaves = |at: u32| matches!(ctx.name(at), "ThrowStatement" | "ReturnStatement");
    ctx.descendants(statement).into_iter().any(leaves)
}

fn is_premature(ctx: &Ctx, declaration: u32, variable: u32) -> bool {
    let value = initializer(ctx, variable);
    let stays =
        |value: u32| CLOCKS.iter().any(|clock| ctx.matches_sig(value, clock)) || has_side_effect(ctx, value, &[]);
    if never_used(ctx, variable) || value.is_some_and(stays) {
        return false;
    }
    let used: Vec<Symbol> = value.map_or_default(|value| {
        let references = node_and_below(ctx, value).filter(|at| is_reference(ctx, *at));
        references.filter_map(|at| symbol(ctx, at)).collect()
    });
    let siblings = ctx.parent(declaration).map_or_default(|parent| ctx.kids(parent));
    let after = siblings.iter().copied().skip_while(|at| *at != declaration).skip(1);
    for statement in after.filter(|at| ctx.is_statement(*at)) {
        if reads(ctx, statement, variable) || !used.is_empty() && has_side_effect(ctx, statement, &used) {
            return false;
        }
        if may_leave(ctx, statement) {
            return true;
        }
    }
    false
}

pub fn premature_declaration(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &declaration in ctx.all("LocalVariableDeclaration") {
        let is_header = |parent: u32| matches!(ctx.name(parent), "ForInit" | "Resource");
        if ctx.parent(declaration).is_some_and(is_header) {
            continue;
        }
        let variables = ctx.declared_variables(declaration);
        let premature = variables.filter(|variable| is_premature(ctx, declaration, *variable));
        out.extend(premature.map(|variable| hit_with(declaration, &[&ctx.text(variable, "Name")])));
    }
}
