//! Lambdas that only call a method with their own parameters.
use super::printer::pretty;
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::hit_with;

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
const LITERALS: &[&str] = &[
    "StringLiteral",
    "NumericLiteral",
    "CharLiteral",
    "BooleanLiteral",
    "NullLiteral",
];

fn parameters(ctx: &Ctx, lambda: u32) -> Vec<u32> {
    ctx.kid(lambda, "LambdaParameterList")
        .map(|list| ctx.kids_named(list, "LambdaParameter").collect())
        .unwrap_or_default()
}

fn variable(ctx: &Ctx, parameter: u32) -> Option<u32> {
    ctx.kid(parameter, "VariableId")
}

fn refers_to(ctx: &Ctx, expr: Option<u32>, variable: Option<u32>) -> bool {
    let (Some(expr), Some(variable)) = (expr, variable) else {
        return false;
    };
    matches!(ctx.name(expr), "VariableAccess" | "FieldAccess") && ctx.usages().declaration(expr) == Some(variable)
}

fn peel_casts(ctx: &Ctx, expr: Option<u32>) -> Option<u32> {
    let mut at = expr?;
    while ctx.is(at, "CastExpression") {
        at = *ctx.kids(at).last()?;
    }
    Some(at)
}

fn can_be_transformed(ctx: &Ctx, lambda: u32, call: u32) -> bool {
    if ctx.resolved(call).is_none() {
        return false;
    }
    let Some(qualifier) = peel_casts(ctx, ctx.qualifier(call)) else {
        return true;
    };
    let name = ctx.name(qualifier);
    if name == "ConstructorCall" {
        return false;
    }
    if matches!(
        name,
        "TypeExpression" | "SuperExpression" | "ThisExpression" | "ClassLiteral"
    ) || LITERALS.contains(&name)
    {
        return true;
    }
    let receiver_is_method = name == "MethodCall" && ctx.property_flag("ignoreIfReceiverIsMethod", true);
    let may_npe = parameters(ctx, lambda).len() == ctx.arguments(call).len();
    !(may_npe && ctx.property_flag("ignoreIfMayNPE", false)) && !receiver_is_method
}

fn arguments_match(ctx: &Ctx, call: u32, parameters: &[u32]) -> bool {
    let arguments = ctx.arguments(call);
    let start = if parameters.len() == arguments.len() + 1 {
        if !refers_to(ctx, ctx.qualifier(call), variable(ctx, parameters[0])) {
            return false;
        }
        1
    } else if parameters.len() == arguments.len() {
        0
    } else {
        return false;
    };
    arguments
        .iter()
        .enumerate()
        .all(|(at, argument)| refers_to(ctx, Some(*argument), variable(ctx, parameters[at + start])))
}

fn simple_name(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn reference(ctx: &Ctx, lambda: u32, call: u32) -> String {
    let Some((resolved, _)) = ctx.resolved(call) else {
        return String::new();
    };
    let declaring = resolved.declaring.clone();
    let mut out = String::new();
    let qualifier = ctx.qualifier(call);
    if (qualifier.is_none() && resolved.method.is_static) || parameters(ctx, lambda).len() != ctx.arguments(call).len()
    {
        out.push_str(simple_name(&declaring));
    } else if let Some(qualifier) = qualifier {
        let wrap = !PRIMARY.contains(&ctx.name(qualifier));
        if wrap {
            out.push('(');
        }
        out.push_str(&pretty(ctx, qualifier));
        if wrap {
            out.push(')');
        }
    } else {
        let index = ctx.machine.resolver.index;
        let enclosing = ctx.enclosing(call, TYPE_DECLARATIONS);
        let receiver = std::iter::successors(enclosing, |at| ctx.enclosing(*at, TYPE_DECLARATIONS)).find(|at| {
            ctx.class_name(*at)
                .is_some_and(|name| index.is_subtype(&name, &declaring))
        });
        match receiver {
            Some(receiver) if Some(receiver) != enclosing => {
                out.push_str(&ctx.text(receiver, "SimpleName"));
                out.push_str(".this");
            }
            _ => out.push_str("this"),
        }
    }
    out.push_str("::");
    out.push_str(&ctx.method_name(call));
    out
}

pub fn lambda_can_be_method_reference(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &lambda in ctx.all("LambdaExpression") {
        let Some(body) = ctx.kids(lambda).last().copied() else {
            continue;
        };
        let expression = if ctx.is(body, "Block") {
            match ctx.kids(body) {
                [only] if ctx.is(*only, "ReturnStatement") => ctx.nth(*only, 0),
                _ => None,
            }
        } else if ctx.is(body, "LambdaParameterList") {
            None
        } else {
            Some(body)
        };
        let Some(call) = expression.filter(|expr| ctx.is(*expr, "MethodCall")) else {
            continue;
        };
        let listed = parameters(ctx, lambda);
        if listed.iter().any(|parameter| !ctx.annotations(*parameter).is_empty()) {
            continue;
        }
        if can_be_transformed(ctx, lambda, call) && arguments_match(ctx, call, &listed) {
            out.push(hit_with(lambda, &[&reference(ctx, lambda, call)]));
        }
    }
}
