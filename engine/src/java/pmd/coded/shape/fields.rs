//! Final instance fields whose value is the same for every instance.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;

const LITERALS: &[&str] = &[
    "StringLiteral",
    "NumericLiteral",
    "CharLiteral",
    "BooleanLiteral",
    "NullLiteral",
];
const BODY_DECLARATIONS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "FieldDeclaration",
    "Initializer",
    "EnumConstant",
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
];

/// The variable a name stands for, when it is a static field.
fn static_field(ctx: &Ctx, access: u32) -> bool {
    if let Some(variable) = ctx.usages().declaration(access) {
        return (ctx.flag(variable, "Field") || ctx.flag(variable, "EnumConstant")) && ctx.flag(variable, "Static");
    }
    ctx.field_modifiers(access).is_some_and(|(fixed, _)| fixed)
}

fn allowed(ctx: &Ctx, expr: u32) -> bool {
    let name = ctx.name(expr);
    if LITERALS.contains(&name) || matches!(name, "ClassLiteral" | "TypeExpression") {
        return true;
    }
    if ctx.flag(expr, "CompileTimeConstant") && !(name == "ArrayInitializer" && !ctx.kids(expr).is_empty()) {
        return true;
    }
    let array_length = name == "FieldAccess"
        && ctx.text(expr, "Name") == "length"
        && ctx
            .nth(expr, 0)
            .and_then(|on| ctx.type_of(on))
            .is_some_and(|kind| matches!(kind, crate::java::types::model::Type::Array(_)));
    if array_length {
        let Some(on) = ctx.nth(expr, 0).filter(|on| ctx.is(*on, "VariableAccess")) else {
            return false;
        };
        let Some(variable) = ctx.usages().declaration(on) else {
            return false;
        };
        return ctx.flag(variable, "Field")
            && ctx.flag(variable, "Static")
            && initializer(ctx, variable).is_some_and(|value| ctx.flag(value, "CompileTimeConstant"));
    }
    match name {
        "VariableAccess" | "FieldAccess" => static_field(ctx, expr),
        "ArrayAllocation" => match ctx.kid(expr, "ArrayInitializer") {
            Some(initializer) => ctx.kids(initializer).is_empty(),
            None => ctx
                .kid(expr, "ArrayType")
                .and_then(|kind| ctx.kid(kind, "ArrayDimensions"))
                .is_some_and(|dims| {
                    ctx.kids_named(dims, "ArrayDimExpr").all(|dim| {
                        ctx.nth(dim, 0).is_some_and(|length| {
                            ctx.is(length, "NumericLiteral")
                                && ctx.flag(length, "IntLiteral")
                                && ctx.whole(length, "ValueAsInt") == Some(0)
                        })
                    })
                }),
        },
        "InfixExpression" => ctx.kids(expr).len() == 2 && ctx.kids(expr).iter().all(|operand| allowed(ctx, *operand)),
        _ => false,
    }
}

fn initializer(ctx: &Ctx, variable: u32) -> Option<u32> {
    let declarator = ctx
        .parent(variable)
        .filter(|parent| ctx.is(*parent, "VariableDeclarator"))?;
    ctx.kids(declarator).iter().copied().find(|kid| *kid != variable)
}

fn used_for_synchronization(ctx: &Ctx, variable: u32) -> bool {
    ctx.usages().of_variable(variable).iter().any(|usage| {
        ctx.parent(*usage)
            .is_some_and(|parent| ctx.is(parent, "SynchronizedStatement"))
            && ctx
                .enclosing(*usage, BODY_DECLARATIONS)
                .is_some_and(|owner| !body_static(ctx, owner))
    })
}

fn body_static(ctx: &Ctx, owner: u32) -> bool {
    if ctx.is(owner, "Initializer") {
        return ctx.flag(owner, "Static");
    }
    ctx.kid(owner, "ModifierList").is_some() && ctx.has_modifier(owner, "static")
}

pub fn final_field_could_be_static(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &field in ctx.all("FieldDeclaration") {
        if !ctx.has_modifier(field, "final") || ctx.has_modifier(field, "static") {
            continue;
        }
        let owner = ctx.enclosing(field, crate::java::pmd::coded::ctx::TYPE_DECLARATIONS);
        if owner.is_some_and(|owner| ctx.annotation_present(owner, "lombok.experimental.UtilityClass"))
            || ctx.annotation_present(field, "lombok.Builder.Default")
        {
            continue;
        }
        for declarator in ctx.kids_named(field, "VariableDeclarator") {
            let Some(variable) = ctx.kid(declarator, "VariableId") else {
                continue;
            };
            let Some(value) = initializer(ctx, variable) else {
                continue;
            };
            if allowed(ctx, value) && !used_for_synchronization(ctx, variable) {
                out.push(hit(variable));
            }
        }
    }
}
