//! Control statements with an empty body or branch.
use crate::java::pmd::coded::bestpractices::explicitly_unused;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::pmd::coded::hit_saying;

fn contains_comment(ctx: &Ctx, block: u32) -> bool {
    let text = ctx.source_text(block);
    text.contains("//") || text.contains("/*")
}

fn empty(ctx: &Ctx, node: Option<u32>, allow_comments: bool) -> bool {
    let Some(node) = node else { return false };
    (ctx.is(node, "Block") && ctx.kids(node).is_empty() && !(allow_comments && contains_comment(ctx, node)))
        || ctx.is(node, "EmptyStatement")
}

fn say(out: &mut Vec<Hit>, node: u32, message: &str) {
    out.push(hit_saying(node, message.to_string()));
}

fn simple(ctx: &Ctx, expr: u32) -> bool {
    match ctx.name(expr) {
        "ThisExpression" | "SuperExpression" | "VariableAccess" => true,
        "FieldAccess" => ctx.nth(expr, 0).is_some_and(|on| simple(ctx, on)),
        _ => false,
    }
}

fn try_statement(ctx: &Ctx, node: u32, allow: bool, out: &mut Vec<Hit>) {
    if !empty(ctx, ctx.kid(node, "Block"), allow) {
        return;
    }
    let resources: Vec<u32> = ctx
        .kid(node, "ResourceList")
        .map_or_default(|list| ctx.kids_named(list, "Resource").collect());
    for &resource in &resources {
        let Some(declaration) = ctx.kid(resource, "LocalVariableDeclaration") else {
            let Some(init) = ctx.nth(resource, 0) else { continue };
            if simple(ctx, init) {
                let printed: String = ctx.source_text(init).chars().filter(|c| !c.is_whitespace()).collect();
                out.push(Hit {
                    args: vec![printed],
                    message: Some("Empty try-with-resources statement. Should be written {0}.close()".to_string()),
                    ..hit(node)
                });
                return;
            }
            continue;
        };
        let Some(variable) = ctx.below(declaration).find(|at| ctx.is(*at, "VariableId")) else {
            continue;
        };
        if !ctx.usages().of_variable(variable).is_empty() {
            return;
        }
        if !explicitly_unused(&ctx.text(variable, "Name")) {
            say(
                out,
                node,
                "Empty try-with-resources statement. Rename the resource to `ignored`, `unused` or `_` (Java 22+).",
            );
            return;
        }
    }
    if resources.is_empty() {
        say(out, node, "Empty try body");
    }
}

pub fn empty_control_statement(ctx: &Ctx, out: &mut Vec<Hit>) {
    let allow = ctx.property_flag("allowCommentedBlocks", false);
    let names = [
        "FinallyClause",
        "SynchronizedStatement",
        "TryStatement",
        "DoStatement",
        "Block",
        "ForStatement",
        "ForeachStatement",
        "WhileStatement",
        "IfStatement",
        "SwitchStatement",
        "Initializer",
    ];
    let mut nodes: Vec<u32> = names.iter().flat_map(|name| ctx.all(name).iter().copied()).collect();
    nodes.sort_unstable();
    let last = |node: u32| ctx.kids(node).last().copied();
    for node in nodes {
        match ctx.name(node) {
            "FinallyClause" if empty(ctx, ctx.kid(node, "Block"), allow) => say(out, node, "Empty finally clause"),
            "SynchronizedStatement" if empty(ctx, last(node), allow) => say(out, node, "Empty synchronized statement"),
            "SwitchStatement" if ctx.kids(node).len() == 1 => say(out, node, "Empty switch statement"),
            "Block"
                if empty(ctx, Some(node), allow) && ctx.parent(node).is_some_and(|parent| ctx.is(parent, "Block")) =>
            {
                say(out, node, "Empty block");
            }
            "IfStatement" => {
                if empty(ctx, ctx.nth(node, 1), allow) {
                    say(out, node, "Empty if statement");
                }
                if let Some(otherwise) = ctx.nth(node, 2).filter(|branch| empty(ctx, Some(*branch), allow)) {
                    say(out, otherwise, "Empty else statement");
                }
            }
            "WhileStatement" if empty(ctx, last(node), allow) => say(out, node, "Empty while statement"),
            "ForStatement" if empty(ctx, last(node), allow) => say(out, node, "Empty for statement"),
            "ForeachStatement" => {
                let variable = ctx.below(node).find(|at| ctx.is(*at, "VariableId"));
                if !variable.is_some_and(|variable| explicitly_unused(&ctx.text(variable, "Name")))
                    && empty(ctx, last(node), allow)
                {
                    say(out, node, "Empty foreach statement");
                }
            }
            "DoStatement" if empty(ctx, ctx.nth(node, 0), allow) => say(out, node, "Empty do..while statement"),
            "Initializer" if empty(ctx, ctx.kid(node, "Block"), allow) => say(out, node, "Empty initializer statement"),
            "TryStatement" => try_statement(ctx, node, allow, out),
            _ => {}
        }
    }
}
