//! PMD `PrettyPrintingUtil.prettyPrint` for expressions.
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::coded::message::written_type;
use crate::java::pmd::coded::redundant::{Need, needs};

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
                .map(|id| ctx.text(id, "Name"))
                .unwrap_or_default()
        })
        .collect();
    match names.as_slice() {
        [one] => out.push_str(one),
        _ => {
            out.push('(');
            out.push_str(&names.join(", "));
            out.push(')');
        }
    }
}

fn print(ctx: &Ctx, node: u32, out: &mut String) {
    let name = ctx.name(node);
    match name {
        _ if ctx.type_node(node) => written_type(ctx, node, out),
        _ if LITERALS.contains(&name) => out.push_str(bare_text(ctx, node)),
        "TypeExpression" => {
            if let Some(kind) = type_kid(ctx, node) {
                written_type(ctx, kind, out);
            }
        }
        "CastExpression" => {
            out.push('(');
            if let Some(kind) = type_kid(ctx, node) {
                written_type(ctx, kind, out);
            }
            out.push_str(") ");
            if let Some(value) = ctx.kids(node).last() {
                print(ctx, *value, out);
            }
        }
        "ClassLiteral" => {
            if let Some(kind) = type_kid(ctx, node) {
                written_type(ctx, kind, out);
            }
            out.push_str(".class");
        }
        "FieldAccess" => {
            qualifier(ctx, node, out);
            out.push_str(&ctx.text(node, "Name"));
        }
        "VariableAccess" | "AmbiguousName" => out.push_str(&ctx.text(node, "Name")),
        "ThisExpression" => this_or_super(ctx, node, "this", out),
        "SuperExpression" => this_or_super(ctx, node, "super", out),
        "ArrayAccess" => {
            if let (Some(on), Some(index)) = (ctx.nth(node, 0), ctx.nth(node, 1)) {
                print(ctx, on, out);
                out.push('[');
                print(ctx, index, out);
                out.push(']');
            }
        }
        "InfixExpression" => {
            if let (Some(left), Some(right)) = (ctx.nth(node, 0), ctx.nth(node, 1)) {
                operand(ctx, left, node, out);
                out.push_str(&format!(" {} ", ctx.text(node, "Operator")));
                operand(ctx, right, node, out);
            }
        }
        "UnaryExpression" => {
            out.push_str(&ctx.text(node, "Operator"));
            if let Some(value) = ctx.nth(node, 0) {
                operand(ctx, value, node, out);
            }
        }
        "ConditionalExpression" => {
            for (at, part) in ctx.kids(node).iter().enumerate() {
                if at > 0 {
                    out.push_str(if at == 1 { " ? " } else { " : " });
                }
                operand(ctx, *part, node, out);
            }
        }
        "LambdaExpression" => {
            if let Some(list) = ctx.kid(node, "LambdaParameterList") {
                lambda_parameters(ctx, list, out);
            }
            out.push_str(" -> ");
            match ctx.kids(node).last() {
                Some(body) if !ctx.is(*body, "Block") && !ctx.is(*body, "LambdaParameterList") => {
                    print(ctx, *body, out)
                }
                _ => out.push_str("{ ... }"),
            }
        }
        "MethodCall" => {
            qualifier(ctx, node, out);
            type_arguments(ctx, node, out);
            out.push_str(&ctx.method_name(node));
            arguments(ctx, node, out);
        }
        "ConstructorCall" => {
            if let Some(on) = ctx
                .nth(node, 0)
                .filter(|first| !ctx.type_node(*first) && !matches!(ctx.name(*first), "TypeArguments" | "ArgumentList"))
            {
                operand(ctx, on, node, out);
                out.push('.');
            }
            out.push_str("new ");
            type_arguments(ctx, node, out);
            if let Some(kind) = ctx.kid(node, "ClassType") {
                written_type(ctx, kind, out);
            }
            arguments(ctx, node, out);
        }
        "MethodReference" => {
            if let Some(on) = ctx.nth(node, 0) {
                operand(ctx, on, node, out);
            }
            out.push_str("::");
            type_arguments(ctx, node, out);
            out.push_str(&ctx.method_name(node));
        }
        _ => out.push_str(&format!("<<NOT_IMPLEMENTED: {name}>>")),
    }
}
