//! PMD `PrettyPrintingUtil.prettyPrint` for expressions.
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::coded::message::written_type;
use crate::java::pmd::coded::redundant::{Need, needs};
use std::fmt::Write as _;

const MAX_ARG_LENGTH: usize = 20;
const LITERALS: &[&str] = &[
    "StringLiteral",
    "NumericLiteral",
    "CharLiteral",
    "BooleanLiteral",
    "NullLiteral",
];

pub fn pretty(ctx: &Ctx, node: u32) -> String {
    let mut out = String::new();
    print(ctx, node, &mut out);
    out
}

/// The written text of a node without the parentheses around it.
fn bare_text<'a>(ctx: &'a Ctx, node: u32) -> &'a str {
    let mut text = ctx.source_text(node).trim();
    for _ in 0..ctx.whole(node, "ParenthesisDepth").unwrap_or(0) {
        text = text
            .strip_prefix('(')
            .and_then(|inner| inner.strip_suffix(')'))
            .map_or(text, str::trim);
    }
    text
}

fn type_kid(ctx: &Ctx, node: u32) -> Option<u32> {
    ctx.kids(node).iter().copied().find(|kid| ctx.type_node(*kid))
}

fn in_parens(ctx: &Ctx, node: u32, out: &mut String) {
    out.push('(');
    print(ctx, node, out);
    out.push(')');
}

fn operand(ctx: &Ctx, operand: u32, parent: u32, out: &mut String) {
    if ctx.flag(operand, "Parenthesized") && needs(ctx, operand, Some(parent)) != Need::Never {
        in_parens(ctx, operand, out);
    } else {
        print(ctx, operand, out);
    }
}

fn qualifier(ctx: &Ctx, node: u32, out: &mut String) {
    if let Some(on) = ctx.qualifier(node) {
        operand(ctx, on, node, out);
        out.push('.');
    }
}

fn type_arguments(ctx: &Ctx, node: u32, out: &mut String) {
    let Some(arguments) = ctx.kid(node, "TypeArguments") else {
        return;
    };
    out.push('<');
    for (at, argument) in ctx.kids(arguments).iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        written_type(ctx, *argument, out);
    }
    out.push('>');
}

fn arguments(ctx: &Ctx, node: u32, out: &mut String) {
    let listed = ctx.arguments(node);
    if listed.is_empty() {
        out.push_str("()");
        return;
    }
    let start = out.len();
    out.push('(');
    for (at, argument) in listed.into_iter().enumerate() {
        if out[start..].encode_utf16().count() >= MAX_ARG_LENGTH {
            out.push_str("...");
            break;
        } else if at > 0 {
            out.push_str(", ");
        }
        print(ctx, argument, out);
    }
    out.push(')');
}

fn this_or_super(ctx: &Ctx, node: u32, word: &str, out: &mut String) {
    if let Some(on) = ctx.nth(node, 0) {
        print(ctx, on, out);
        out.push('.');
    }
    out.push_str(word);
}

fn lambda_parameters(ctx: &Ctx, list: u32, out: &mut String) {
    let names: Vec<String> = ctx
        .kids_named(list, "LambdaParameter")
        .map(|parameter| {
            ctx.kid(parameter, "VariableId")
                .map_or_default(|id| ctx.text(id, "Name"))
        })
        .collect();
    if let [one] = names.as_slice() {
        out.push_str(one);
    } else {
        out.push('(');
        out.push_str(&names.join(", "));
        out.push(')');
    }
}

fn write_type_kid(ctx: &Ctx, node: u32, out: &mut String) {
    if let Some(kind) = type_kid(ctx, node) {
        written_type(ctx, kind, out);
    }
}

fn cast(ctx: &Ctx, node: u32, out: &mut String) {
    out.push('(');
    write_type_kid(ctx, node, out);
    out.push_str(") ");
    if let Some(value) = ctx.kids(node).last() {
        print(ctx, *value, out);
    }
}

fn array_access(ctx: &Ctx, node: u32, out: &mut String) {
    if let (Some(on), Some(index)) = (ctx.nth(node, 0), ctx.nth(node, 1)) {
        print(ctx, on, out);
        out.push('[');
        print(ctx, index, out);
        out.push(']');
    }
}

fn infix(ctx: &Ctx, node: u32, out: &mut String) {
    if let (Some(left), Some(right)) = (ctx.nth(node, 0), ctx.nth(node, 1)) {
        operand(ctx, left, node, out);
        let _ = write!(out, " {} ", ctx.text(node, "Operator"));
        operand(ctx, right, node, out);
    }
}

fn unary(ctx: &Ctx, node: u32, out: &mut String) {
    out.push_str(&ctx.text(node, "Operator"));
    if let Some(value) = ctx.nth(node, 0) {
        operand(ctx, value, node, out);
    }
}

fn conditional(ctx: &Ctx, node: u32, out: &mut String) {
    for (part, before) in ctx.kids(node).iter().zip(["", " ? ", " : "]) {
        out.push_str(before);
        operand(ctx, *part, node, out);
    }
}

fn lambda(ctx: &Ctx, node: u32, out: &mut String) {
    if let Some(list) = ctx.kid(node, "LambdaParameterList") {
        lambda_parameters(ctx, list, out);
    }
    out.push_str(" -> ");
    match ctx.kids(node).last() {
        Some(body) if !matches!(ctx.name(*body), "Block" | "LambdaParameterList") => print(ctx, *body, out),
        _ => out.push_str("{ ... }"),
    }
}

fn method_call(ctx: &Ctx, node: u32, out: &mut String) {
    qualifier(ctx, node, out);
    type_arguments(ctx, node, out);
    out.push_str(&ctx.method_name(node));
    arguments(ctx, node, out);
}

fn constructor_call(ctx: &Ctx, node: u32, out: &mut String) {
    let is_outer =
        |first: &u32| !ctx.type_node(*first) && !matches!(ctx.name(*first), "TypeArguments" | "ArgumentList");
    if let Some(outer) = ctx.nth(node, 0).filter(is_outer) {
        operand(ctx, outer, node, out);
        out.push('.');
    }
    out.push_str("new ");
    type_arguments(ctx, node, out);
    if let Some(kind) = ctx.kid(node, "ClassType") {
        written_type(ctx, kind, out);
    }
    arguments(ctx, node, out);
}

fn method_reference(ctx: &Ctx, node: u32, out: &mut String) {
    if let Some(on) = ctx.nth(node, 0) {
        operand(ctx, on, node, out);
    }
    out.push_str("::");
    type_arguments(ctx, node, out);
    out.push_str(&ctx.method_name(node));
}

const COMPOUND: &[(&str, fn(&Ctx, u32, &mut String))] = &[
    ("TypeExpression", write_type_kid),
    ("CastExpression", cast),
    ("ArrayAccess", array_access),
    ("InfixExpression", infix),
    ("UnaryExpression", unary),
    ("ConditionalExpression", conditional),
    ("LambdaExpression", lambda),
    ("MethodCall", method_call),
    ("ConstructorCall", constructor_call),
    ("MethodReference", method_reference),
];

fn print(ctx: &Ctx, node: u32, out: &mut String) {
    let name = ctx.name(node);
    if let Some((_, print)) = COMPOUND.iter().find(|(known, _)| *known == name) {
        return print(ctx, node, out);
    }
    match name {
        _ if ctx.type_node(node) => written_type(ctx, node, out),
        _ if LITERALS.contains(&name) => out.push_str(bare_text(ctx, node)),
        "ClassLiteral" => {
            write_type_kid(ctx, node, out);
            out.push_str(".class");
        }
        "FieldAccess" => {
            qualifier(ctx, node, out);
            out.push_str(&ctx.text(node, "Name"));
        }
        "VariableAccess" | "AmbiguousName" => out.push_str(&ctx.text(node, "Name")),
        "ThisExpression" => this_or_super(ctx, node, "this", out),
        "SuperExpression" => this_or_super(ctx, node, "super", out),
        _ => {
            let _ = write!(out, "<<NOT_IMPLEMENTED: {name}>>");
        }
    }
}
