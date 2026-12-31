//! Exceptions thrown to be caught in the same method, and thrown `NullPointerException`s.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::metrics::grouped;
use crate::java::pmd::coded::{hit, hit_with};
use crate::java::types::model::Type;

const BODY_DECLARATIONS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "FieldDeclaration",
    "Initializer",
    "EnumConstant",
];
const NULL_POINTER: &str = "java.lang.NullPointerException";

/// Whether PMD takes an exception for one the parameter catches; `null` and an exception it does not
/// know fit any class.
fn is_caught(ctx: &Ctx, thrown: Option<&Type>, parameter: u32) -> bool {
    let machine = ctx.machine;
    let is_known = |thrown: &&Type| !matches!(thrown, Type::Null) && !machine.unresolved(thrown);
    let Some(thrown) = thrown.filter(is_known) else {
        return true;
    };
    let written = ctx.declared_type(parameter);
    let caught = written.map_or_default(|written| match ctx.name(written) {
        "UnionType" => ctx.kids(written).to_vec(),
        _ => vec![written],
    });
    let index = machine.resolver.index;
    let fits = |kind: Type| index.is_subtype(&thrown.erased().name(), &kind.erased().name());
    caught.into_iter().any(|kind| ctx.type_of(kind).is_some_and(fits))
}

/// PMD's `JavaAstUtils.isJustRethrowException`.
fn just_rethrows(ctx: &Ctx, clause: u32, parameter: u32) -> bool {
    let body = ctx.kid(clause, "Block").map_or_default(|body| ctx.kids(body));
    let [statement] = body[..] else { return false };
    let thrown = ctx.nth(statement, 0).filter(|_| ctx.is(statement, "ThrowStatement"));
    let caught = ctx.kid(parameter, "VariableId");
    thrown.is_some_and(|thrown| caught.is_some() && ctx.usages().declaration(thrown) == caught)
}

/// The first catch clause of a `try` that catches the exception, unless it throws the exception on.
fn catching(ctx: &Ctx, statement: u32, thrown: Option<&Type>) -> Option<u32> {
    let mut clauses = ctx
        .kids_named(statement, "CatchClause")
        .filter_map(|clause| Some((clause, ctx.kid(clause, "CatchParameter")?)));
    let (clause, parameter) = clauses.find(|(_, parameter)| is_caught(ctx, thrown, *parameter))?;
    (!just_rethrows(ctx, clause, parameter)).then_some(clause)
}

/// The catch clause of the same method that a thrown exception ends up in.
fn caught_by(ctx: &Ctx, throw: u32) -> Option<u32> {
    let thrown = ctx.type_of(ctx.nth(throw, 0)?);
    let mut at = ctx.parent(throw);
    while let Some(node) = at.filter(|at| !BODY_DECLARATIONS.contains(&ctx.name(*at))) {
        if ctx.is(node, "CatchClause") {
            at = ctx.parent(node).and_then(|statement| ctx.parent(statement));
            continue;
        }
        if ctx.is(node, "TryStatement")
            && let Some(clause) = catching(ctx, node, thrown.as_ref())
        {
            return Some(clause);
        }
        at = ctx.parent(node);
    }
    None
}

pub fn exception_as_flow_control(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &throw in ctx.all("ThrowStatement") {
        if let Some(clause) = caught_by(ctx, throw) {
            let line = grouped(ctx.whole(throw, "BeginLine").unwrap_or(0));
            out.push(hit_with(clause, &[&line]));
        }
    }
}

/// Whether an expression names a local variable or a parameter.
fn is_local(ctx: &Ctx, access: u32) -> bool {
    let is_own = |variable: u32| {
        let owner = ctx.parent(variable);
        !ctx.flag(variable, "Field") && owner.is_none_or(|owner| !ctx.is(owner, "EnumConstant"))
    };
    ctx.is(access, "VariableAccess") && ctx.usages().declaration(access).is_some_and(is_own)
}

/// Whether only `NullPointerException`s reach a use of a local variable or parameter. A `switch` has the type of the
/// variable it is assigned to.
fn holds_null_pointer(ctx: &Ctx, thrown: u32) -> bool {
    let reaching = || ctx.flow().reaching_definitions(ctx, thrown);
    is_local(ctx, thrown)
        && reaching().is_some_and(|assigned| {
            let is_one = |value: &u32| {
                ctx.is_expression(*value)
                    && !ctx.is(*value, "SwitchExpression")
                    && ctx.type_is_exactly(*value, NULL_POINTER)
            };
            assigned.iter().all(is_one)
        })
}

pub fn avoid_throwing_null_pointer_exception(ctx: &Ctx, out: &mut Vec<Hit>) {
    for &throw in ctx.all("ThrowStatement") {
        let Some(thrown) = ctx.nth(throw, 0) else { continue };
        if ctx.type_is(thrown, NULL_POINTER) || holds_null_pointer(ctx, thrown) {
            out.push(hit(throw));
        }
    }
}
