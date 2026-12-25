//! Parentheses that change nothing about how an expression is read.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::types::model::Type;

#[derive(PartialEq)]
pub enum Need {
    Always,
    Never,
    Clarifying,
    Balancing,
}

const PRIMARY: &[&str] = &[
    "StringLiteral",
    "NumericLiteral",
    "CharLiteral",
    "BooleanLiteral",
    "NullLiteral",
    "ClassLiteral",
    "ThisExpression",
    "SuperExpression",
    "ArrayAllocation",
    "AmbiguousName",
    "TypeExpression",
    "PatternExpression",
    "VariableAccess",
    "FieldAccess",
    "ArrayAccess",
    "MethodCall",
    "ConstructorCall",
    "MethodReference",
];
const OTHER_EXPRESSIONS: &[&str] = &[
    "AssignmentExpression",
    "CastExpression",
    "ConditionalExpression",
    "InfixExpression",
    "LambdaExpression",
    "UnaryExpression",
    "SwitchExpression",
    "ArrayInitializer",
];

fn expression(ctx: &Ctx, id: u32) -> bool {
    PRIMARY.contains(&ctx.name(id)) || OTHER_EXPRESSIONS.contains(&ctx.name(id))
}

fn definitely(yes: bool) -> Need {
    if yes { Need::Always } else { Need::Never }
}

fn necessary_if(yes: bool) -> Need {
    if yes { Need::Always } else { Need::Clarifying }
}

fn unary(ctx: &Ctx, id: u32) -> bool {
    matches!(ctx.name(id), "UnaryExpression" | "CastExpression")
}

/// PMD `BinaryOp.precedenceClass`: higher binds looser.
fn precedence(operator: &str) -> i32 {
    match operator {
        "||" => 9,
        "&&" => 8,
        "|" => 7,
        "^" => 6,
        "&" => 5,
        "==" | "!=" => 4,
        "<=" | ">=" | ">" | "<" | "instanceof" => 3,
        "<<" | ">>" | ">>>" => 2,
        "+" | "-" => 1,
        "*" | "/" | "%" => 0,
        _ => -1,
    }
}

fn primitive(ctx: &Ctx, id: u32) -> Option<&'static str> {
    match ctx.type_of(id) {
        Some(Type::Primitive(name)) => Some(name),
        _ => None,
    }
}

fn numeric(ctx: &Ctx, id: u32) -> bool {
    primitive(ctx, id).is_some_and(|name| !matches!(name, "boolean" | "void"))
}

fn floating(ctx: &Ctx, id: u32) -> bool {
    matches!(primitive(ctx, id), Some("float" | "double"))
}

fn associates_right(ctx: &Ctx, outop: &str, inop: &str, inner: u32, outer: u32) -> bool {
    match inop {
        "&" | "|" | "^" | "&&" | "||" => true,
        "*" => outop == "*",
        "+" | "-" => {
            outop == "+" && primitive(ctx, outer).is_some() == primitive(ctx, inner).is_some() && !floating(ctx, inner)
        }
        _ => false,
    }
}

fn index_in_parent(ctx: &Ctx, id: u32) -> Option<usize> {
    let parent = ctx.parent(id)?;
    ctx.kids(parent).iter().position(|kid| *kid == id)
}

fn infix(ctx: &Ctx, inner: u32, outer: u32) -> Need {
    if !ctx.is(outer, "InfixExpression") {
        if ctx.is(outer, "ConditionalExpression") && index_in_parent(ctx, inner) == Some(0) {
            return Need::Clarifying;
        }
        return necessary_if(unary(ctx, outer) || PRIMARY.contains(&ctx.name(outer)));
    }
    let (inop, outop) = (ctx.text(inner, "Operator"), ctx.text(outer, "Operator"));
    let compared = precedence(&inop).cmp(&precedence(&outop));
    match compared {
        std::cmp::Ordering::Greater => return Need::Always,
        std::cmp::Ordering::Less => return Need::Clarifying,
        std::cmp::Ordering::Equal => {}
    }
    if index_in_parent(ctx, inner) == Some(1) {
        return definitely(!associates_right(ctx, &outop, &inop, inner, outer));
    }
    let right_parenthesized = ctx.nth(outer, 1).is_some_and(|right| ctx.flag(right, "Parenthesized"));
    if precedence(&outop) == 4 && right_parenthesized {
        Need::Balancing
    } else if outop == "+" && precedence(&inop) == 1 && numeric(ctx, inner) && !numeric(ctx, outer) {
        Need::Clarifying
    } else {
        Need::Never
    }
}

/// PMD `UselessParenthesesRule.needsParentheses`.
pub fn needs(ctx: &Ctx, inner: u32, outer: Option<u32>) -> Need {
    let Some(outer) = outer.filter(|outer| expression(ctx, *outer)) else {
        return Need::Never;
    };
    if ctx.whole(inner, "ParenthesisDepth").unwrap_or(1) > 1 {
        return Need::Never;
    }
    let name = ctx.name(inner);
    if PRIMARY.contains(&name) || name == "SwitchExpression" {
        return Need::Never;
    }
    if ctx.is(outer, "LambdaExpression") {
        if name == "LambdaExpression" {
            return Need::Never;
        }
        let nested = ctx
            .parent(outer)
            .is_some_and(|around| ctx.is(around, "ConditionalExpression"));
        return definitely(name == "ConditionalExpression" && nested);
    }
    match name {
        "AssignmentExpression" => definitely(!ctx.is(outer, "AssignmentExpression")),
        "ConditionalExpression" if ctx.is(outer, "ConditionalExpression") => {
            definitely(index_in_parent(ctx, inner) != Some(2))
        }
        "ConditionalExpression" => necessary_if(!ctx.is(outer, "AssignmentExpression")),
        "LambdaExpression" if ctx.is(outer, "ConditionalExpression") => Need::Clarifying,
        "LambdaExpression" => definitely(!ctx.is(outer, "AssignmentExpression")),
        "InfixExpression" => infix(ctx, inner, outer),
        _ if unary(ctx, inner) => {
            if unary(ctx, outer) {
                Need::Never
            } else {
                necessary_if(PRIMARY.contains(&ctx.name(outer)))
            }
        }
        _ => Need::Always,
    }
}

pub fn useless_parentheses(ctx: &Ctx, out: &mut Vec<Hit>) {
    let report_clarifying = !ctx.property_flag("ignoreClarifying", true);
    let report_balancing = !ctx.property_flag("ignoreBalancing", true);
    let mut nodes: Vec<u32> = PRIMARY
        .iter()
        .chain(OTHER_EXPRESSIONS)
        .flat_map(|name| ctx.all(name).iter().copied())
        .collect();
    nodes.sort_unstable();
    for node in nodes {
        if !ctx.flag(node, "Parenthesized") {
            continue;
        }
        let need = needs(ctx, node, ctx.parent(node));
        if need == Need::Never
            || (report_clarifying && need == Need::Clarifying)
            || (report_balancing && need == Need::Balancing)
        {
            out.push(hit(node));
        }
    }
}
