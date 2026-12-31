//! Naming conventions for methods, local variables and parameters.
use super::{CAMEL_CASE, Convention};
use crate::java::pmd::coded::ctx::{Ctx, Hit};

pub fn method_naming_conventions(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &method in ctx.all("MethodDeclaration") {
        if ctx.flag(method, "Overridden") {
            continue;
        }
        let (property, default, kind) = if ctx.has_modifier(method, "native") {
            ("nativePattern", CAMEL_CASE, "native method")
        } else if ctx.has_modifier(method, "static") {
            ("staticPattern", CAMEL_CASE, "static method")
        } else if ctx.is_junit5_method(method) {
            ("junit5TestPattern", CAMEL_CASE, "JUnit 5 test method")
        } else if ctx.is_junit4_method(method) {
            ("junit4TestPattern", CAMEL_CASE, "JUnit 4 test method")
        } else if ctx.is_junit3_method(method) {
            ("junit3TestPattern", "test[A-Z0-9][a-zA-Z0-9]*", "JUnit 3 test method")
        } else {
            ("methodPattern", CAMEL_CASE, "instance method")
        };
        let name = ctx.text(method, "Name");
        let convention = Convention {
            property,
            default,
            kind,
        };
        out.extend(convention.check(ctx, method, &name));
    }
}

fn grand(ctx: &Ctx, variable: u32, up: usize) -> Option<&'static str> {
    ctx.ancestors(variable).nth(up).map(|at| ctx.name(at))
}

/// PMD `ASTVariableId.isFinal`: written final, or a `lombok.val` type.
pub fn is_final(ctx: &Ctx, variable: u32) -> bool {
    if ctx.flag(variable, "Final") {
        return true;
    }
    let declaration = ctx
        .ancestors(variable)
        .find(|at| ctx.kid(*at, "ModifierList").is_some());
    let written = declaration.and_then(|at| ctx.kids(at).iter().copied().find(|kid| ctx.type_node(*kid)));
    written.is_some_and(|written| {
        ctx.is(written, "ClassType")
            && ctx.text(written, "SimpleName") == "val"
            && ctx.type_is_exactly(written, "lombok.val")
    })
}

fn unnamed(ctx: &Ctx, variable: u32) -> bool {
    ctx.text(variable, "Name") == "_"
}

pub fn local_variable_naming_conventions(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &variable in ctx.all("VariableId") {
        if unnamed(ctx, variable) {
            continue;
        }
        let (property, kind) = if grand(ctx, variable, 0) == Some("CatchParameter") {
            ("catchParameterPattern", "exception block parameter")
        } else if grand(ctx, variable, 1) == Some("LocalVariableDeclaration")
            && !matches!(grand(ctx, variable, 2), Some("Resource" | "ForeachStatement"))
        {
            if is_final(ctx, variable) {
                ("finalVarPattern", "final local variable")
            } else {
                ("localVarPattern", "local variable")
            }
        } else {
            continue;
        };
        let name = ctx.text(variable, "Name");
        let convention = Convention {
            property,
            default: CAMEL_CASE,
            kind,
        };
        out.extend(convention.check(ctx, variable, &name));
    }
}

pub fn formal_parameter_naming_conventions(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &variable in ctx.all("VariableId") {
        if unnamed(ctx, variable) {
            continue;
        }
        let parent = ctx.parent(variable).map(|at| ctx.name(at));
        let (property, kind) = match parent {
            Some("LambdaParameter") if lambda_type_inferred(ctx, variable) => {
                ("lambdaParameterPattern", "lambda parameter")
            }
            Some("LambdaParameter") => ("explicitLambdaParameterPattern", "explicitly-typed lambda parameter"),
            Some("FormalParameter") if is_final(ctx, variable) => {
                ("finalMethodParameterPattern", "final method parameter")
            }
            Some("FormalParameter") => ("methodParameterPattern", "method parameter"),
            _ => continue,
        };
        let name = ctx.text(variable, "Name");
        let convention = Convention {
            property,
            default: CAMEL_CASE,
            kind,
        };
        out.extend(convention.check(ctx, variable, &name));
    }
}

/// PMD `isTypeInferred` for a lambda parameter: no written type, or a lombok `val`/`var` type.
fn lambda_type_inferred(ctx: &Ctx, variable: u32) -> bool {
    let Some(parameter) = ctx.parent(variable) else {
        return true;
    };
    let Some(written) = ctx.kids(parameter).iter().copied().find(|kid| ctx.type_node(*kid)) else {
        return true;
    };
    ctx.is(written, "ClassType")
        && matches!(ctx.text(written, "SimpleName").as_str(), "val" | "var")
        && (ctx.type_is_exactly(written, "lombok.val") || ctx.type_is_exactly(written, "lombok.var"))
}
