//! Catch clauses whose bodies do the same thing.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::message::written_type;

struct Token<'a> {
    kind: &'a str,
    text: &'a str,
}

const INVOCATIONS: &[&str] = &[
    "MethodCall",
    "ConstructorCall",
    "ExplicitConstructorInvocation",
    "EnumConstant",
];

/// The tokens of a node's source, comments left out, as PMD's token chain has them.
fn tokens<'a>(ctx: &'a Ctx, id: u32) -> Vec<Token<'a>> {
    let node = &ctx.tree.nodes[id as usize];
    let (start, end) = (node.start, node.end);
    let text = &ctx.file.text;
    let mut out = Vec::new();
    let root = ctx.file.tree.root_node();
    let Some(top) = root.descendant_for_byte_range(start, end) else {
        return out;
    };
    crate::engine::source::walk(top, |leaf| {
        let inside = leaf.start_byte() >= start && leaf.end_byte() <= end && leaf.end_byte() > leaf.start_byte();
        if leaf.child_count() == 0 && inside && !leaf.kind().ends_with("comment") {
            let kind = if leaf.kind() == "type_identifier" {
                "identifier"
            } else {
                leaf.kind()
            };
            out.push(Token {
                kind,
                text: &text[leaf.start_byte()..leaf.end_byte()],
            });
        }
    });
    out
}

/// PMD `JavaAstUtils.tokenEquals` with a renaming of the first node's names.
fn token_equals(ctx: &Ctx, first: u32, other: u32, from: &str, to: &str) -> bool {
    let (ours, theirs) = (tokens(ctx, first), tokens(ctx, other));
    if ours.len() != theirs.len() {
        return false;
    }
    let mut last = "";
    for (at, (one, two)) in ours.iter().zip(&theirs).enumerate() {
        if one.kind != two.kind {
            return false;
        }
        let renamed = one.kind == "identifier"
            && last != "."
            && last != "::"
            && ours.get(at + 1).is_some_and(|next| next.text != "(")
            && one.text == from;
        let mapped = if renamed { to } else { one.text };
        if two.text != mapped {
            return false;
        }
        last = one.text;
    }
    true
}

fn same_target(ctx: &Ctx, one: u32, two: u32) -> bool {
    let target = |call: u32| {
        ctx.resolved(call).map(|(resolved, _)| {
            (
                resolved.declaring,
                resolved.method.name.clone(),
                resolved.method.parameters.clone(),
            )
        })
    };
    target(one) == target(two)
}

fn same_structure(ctx: &Ctx, one: u32, two: u32) -> bool {
    let (ours, theirs) = (ctx.kids(one), ctx.kids(two));
    if ours.len() != theirs.len() || ctx.name(one) != ctx.name(two) {
        return false;
    }
    if INVOCATIONS.contains(&ctx.name(one)) && !same_target(ctx, one, two) {
        return false;
    }
    ours.iter().zip(theirs).all(|(a, b)| same_structure(ctx, *a, *b))
}

fn parameter_name(ctx: &Ctx, clause: u32) -> String {
    ctx.kid(clause, "CatchParameter")
        .map(|parameter| ctx.text(parameter, "Name"))
        .unwrap_or_default()
}

fn equivalent(ctx: &Ctx, one: u32, two: u32) -> bool {
    let (Some(first), Some(second)) = (ctx.kid(one, "Block"), ctx.kid(two, "Block")) else {
        return false;
    };
    token_equals(ctx, first, second, &parameter_name(ctx, one), &parameter_name(ctx, two))
        && same_structure(ctx, first, second)
}

pub fn identical_catch_branches(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &statement in ctx.all("TryStatement") {
        let mut classes: Vec<Vec<u32>> = Vec::new();
        for clause in ctx.kids_named(statement, "CatchClause") {
            match classes.iter_mut().find(|class| equivalent(ctx, clause, class[0])) {
                Some(class) => class.push(clause),
                None => classes.push(vec![clause]),
            }
        }
        for class in classes.iter().filter(|class| class.len() > 1) {
            let mut caught = String::new();
            let written = ctx
                .kid(class[0], "CatchParameter")
                .and_then(|parameter| ctx.kids(parameter).iter().copied().find(|kid| ctx.type_node(*kid)));
            if let Some(written) = written {
                written_type(ctx, written, &mut caught);
            }
            for clause in &class[1..] {
                out.push(hit_with(*clause, &[&caught]));
            }
        }
    }
}
