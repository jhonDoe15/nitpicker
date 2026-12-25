//! Methods that only call the method they override, with the same arguments.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::types::model::Type;

fn own_visibility(ctx: &Ctx, method: u32) -> &'static str {
    ["public", "private", "protected"]
        .into_iter()
        .find(|name| ctx.has_modifier(method, name))
        .unwrap_or("package")
}

fn visibility_of(method: &crate::java::types::model::Method) -> &'static str {
    use crate::java::types::model::flag;
    if method.flags & flag::PUBLIC != 0 {
        "public"
    } else if method.flags & flag::PROTECTED != 0 {
        "protected"
    } else if method.is_private {
        "private"
    } else {
        "package"
    }
}

fn formals(ctx: &Ctx, method: u32) -> Vec<u32> {
    ctx.kid(method, "FormalParameters")
        .map(|list| {
            ctx.kids_named(list, "FormalParameter")
                .filter_map(|formal| ctx.kid(formal, "VariableId"))
                .collect()
        })
        .unwrap_or_default()
}

fn mentions_variable(kind: &Type) -> bool {
    match kind {
        Type::Variable(_) => true,
        Type::Array(element) => mentions_variable(element),
        Type::Class(_, arguments) => arguments.iter().any(mentions_variable),
        _ => false,
    }
}

/// Whether the method the super call resolves to is the one this declaration overrides: the same parameter types,
/// where a parameter written with a type variable of the supertype takes whatever the subtype fills in.
fn calls_overridden(ctx: &Ctx, method: u32, call: u32) -> Option<(&'static str, String)> {
    let (resolved, _) = ctx.resolved(call)?;
    let target = &resolved.method;
    let variables = formals(ctx, method);
    if target.name != ctx.text(method, "Name") || target.parameters.len() != variables.len() || target.is_static {
        return None;
    }
    for (at, variable) in variables.iter().enumerate() {
        let ours = ctx.type_of(*variable)?.erased();
        let generic = target.generic_parameters.get(at).is_some_and(mentions_variable);
        if !generic && target.parameters[at].erased() != ours {
            return None;
        }
    }
    let index = ctx.machine.resolver.index;
    let package = index
        .get(&resolved.declaring)
        .map(|info| info.package.clone())
        .unwrap_or_default();
    Some((visibility_of(target), package))
}

fn same_arguments(ctx: &Ctx, method: u32, call: u32) -> bool {
    let arguments = ctx.arguments(call);
    let variables = formals(ctx, method);
    arguments.len() == variables.len()
        && arguments.iter().zip(&variables).all(|(argument, variable)| {
            matches!(ctx.name(*argument), "VariableAccess" | "FieldAccess")
                && ctx.usages().declaration(*argument) == Some(*variable)
        })
}

pub fn useless_overriding_method(ctx: &Ctx, out: &mut Vec<Hit>) {
    let ignore_annotations = ctx.property_flag("ignoreAnnotations", false);
    let package = ctx.machine.resolver.scope.package.clone();
    for &method in ctx.all("MethodDeclaration") {
        let clone = ctx.text(method, "Name") == "clone"
            && ctx.whole(method, "Arity") == Some(0)
            && !ctx.has_modifier(method, "static");
        let Some(body) = ctx.kid(method, "Block") else { continue };
        if !ctx.flag(method, "Overridden")
            || ["final", "native", "synchronized"]
                .iter()
                .any(|modifier| ctx.has_modifier(method, modifier))
            || clone
        {
            continue;
        }
        let annotated = ctx.annotations(method).into_iter().any(|annotation| {
            !ctx.type_is(annotation, "java.lang.SuppressWarnings") && !ctx.type_is(annotation, "java.lang.Override")
        });
        if !ignore_annotations && annotated {
            continue;
        }
        let [statement] = ctx.kids(body) else { continue };
        if !matches!(ctx.name(*statement), "ExpressionStatement" | "ReturnStatement") {
            continue;
        }
        let [call] = ctx.kids(*statement) else { continue };
        if !ctx.is(*call, "MethodCall") {
            continue;
        }
        let on_super = ctx
            .qualifier(*call)
            .is_some_and(|on| ctx.is(on, "SuperExpression") && ctx.kids(on).is_empty());
        if !on_super || ctx.arguments(*call).len() as i64 != ctx.whole(method, "Arity").unwrap_or(-1) {
            continue;
        }
        let Some((theirs, declared_in)) = calls_overridden(ctx, method, *call) else {
            continue;
        };
        let ours = own_visibility(ctx, method);
        let elevating = ours == "protected" && declared_in != package;
        if ours == theirs && !elevating && same_arguments(ctx, method, *call) {
            out.push(hit(method));
        }
    }
}
