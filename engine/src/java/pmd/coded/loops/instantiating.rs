//! Objects and arrays created anew in each round of a loop.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;

const LOOPS: &[&str] = &["ForStatement", "ForeachStatement", "WhileStatement", "DoStatement"];

/// Whether a loop runs the node again and again: the start of a `for` and what a for-each goes over run once.
fn is_repeated(ctx: &Ctx, creation: u32) -> bool {
    let mut at = Some(creation);
    while let Some(node) = at {
        if LOOPS.contains(&ctx.name(node)) {
            return true;
        }
        let parent = ctx.parent(node);
        let is_iterated = |parent: u32| ctx.is(parent, "ForeachStatement") && ctx.nth(parent, 1) == Some(node);
        let runs_once = ctx.is(node, "ForInit") || parent.is_some_and(is_iterated);
        at = if runs_once {
            parent.and_then(|parent| ctx.parent(parent))
        } else {
            parent
        };
    }
    false
}

fn assigned_to_array(ctx: &Ctx, creation: u32) -> bool {
    let path = std::iter::once(creation).chain(ctx.ancestors(creation));
    let mut steps = path.filter_map(|at| Some((at, ctx.parent(at)?)));
    let assigned = steps.find(|(_, parent)| ctx.is(*parent, "AssignmentExpression"));
    assigned.is_some_and(|(value, assignment)| {
        ctx.nth(assignment, 1) == Some(value) && ctx.nth(assignment, 0).is_some_and(|to| ctx.is(to, "ArrayAccess"))
    })
}

fn given_to_collection(ctx: &Ctx, creation: u32) -> bool {
    let lists = ctx.ancestors(creation).filter(|at| ctx.is(*at, "ArgumentList"));
    lists
        .filter_map(|list| ctx.parent(list))
        .filter(|call| ctx.is(*call, "MethodCall"))
        .filter_map(|call| ctx.qualifier(call))
        .any(|on| ctx.type_is(on, "java.util.Collection"))
}

fn before_break(ctx: &Ctx, creation: u32) -> bool {
    let mut steps = ctx.ancestors(creation).filter_map(|at| Some((at, ctx.parent(at)?)));
    let Some((statement, block)) = steps.find(|(_, parent)| ctx.is(*parent, "Block")) else {
        return false;
    };
    let mut rest = ctx.kids(block).iter().skip_while(|at| **at != statement);
    rest.nth(1).is_some_and(|next| ctx.is(*next, "BreakStatement"))
}

pub fn avoid_instantiating_objects_in_loops(ctx: &Ctx, out: &mut Vec<Hit>) {
    for creation in ctx.all_of(&["ConstructorCall", "ArrayAllocation"]) {
        let is_leaving = |parent: u32| matches!(ctx.name(parent), "ThrowStatement" | "ReturnStatement");
        let is_allowed = ctx.parent(creation).is_some_and(is_leaving)
            || before_break(ctx, creation)
            || assigned_to_array(ctx, creation)
            || given_to_collection(ctx, creation);
        if !is_allowed && is_repeated(ctx, creation) {
            out.push(hit(creation));
        }
    }
}
