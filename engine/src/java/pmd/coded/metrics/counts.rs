//! PMD's rules that compare one plain count with a limit.
use super::{Limit, limit, sums, types};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::pmd::coded::message::receiver;

const DEPTH_LIMIT: Limit = ("problemDepth", 3);
pub const TEN: &[Limit] = &[("minimum", 10)];
pub const THIRTY: &[Limit] = &[("minimum", 30)];
pub const FORTY_FIVE: &[Limit] = &[("minimum", 45)];
pub const DEPTH: &[Limit] = &[DEPTH_LIMIT];

/// The members of a type that have modifiers.
const MEMBERS: &[&str] = &[
    "FieldDeclaration",
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
    "EnumConstant",
];

pub fn excessive_parameter_list(ctx: &Ctx, out: &mut Vec<Hit>) {
    let level = limit(ctx, TEN[0]);
    for &list in ctx.all("FormalParameters") {
        let is_private_constructor = ctx
            .parent(list)
            .is_some_and(|owner| ctx.is(owner, "ConstructorDeclaration") && ctx.text(owner, "Visibility") == "private");
        let parameters = ctx
            .kids_named(list, "FormalParameter")
            .filter(|formal| !receiver(ctx, *formal));
        if !is_private_constructor && parameters.count() as i64 > level {
            out.push(hit(list));
        }
    }
}

pub fn excessive_imports(ctx: &Ctx, out: &mut Vec<Hit>) {
    if ctx.all("ImportDeclaration").len() as i64 >= limit(ctx, THIRTY[0]) {
        out.extend(ctx.all("CompilationUnit").iter().map(|unit| hit(*unit)));
    }
}

pub fn excessive_public_count(ctx: &Ctx, out: &mut Vec<Hit>) {
    let level = limit(ctx, FORTY_FIVE[0]);
    for declaration in types(ctx) {
        let members = MEMBERS.iter().flat_map(|name| ctx.declarations(declaration, name));
        let counted = members.filter(|member| {
            let modifiers = ctx.modifiers(*member, "EffectiveModifiers");
            let has = |wanted: &str| modifiers.iter().any(|modifier| modifier == wanted);
            has("public") && !(ctx.is(*member, "FieldDeclaration") && has("static") && has("final"))
        });
        if counted.count() as i64 >= level {
            out.push(hit(declaration));
        }
    }
}

pub fn switch_density(ctx: &Ctx, out: &mut Vec<Hit>) {
    let switches = ctx.all_of(&["SwitchStatement", "SwitchExpression"]);
    if switches.is_empty() {
        return;
    }
    let level = limit(ctx, TEN[0]) as f64;
    let statements = sums(ctx, |node| i64::from(ctx.is_statement(node)), |node| ctx.boundary(node));
    for switch in switches {
        let labels: usize = ctx
            .kids(switch)
            .iter()
            .filter_map(|branch| ctx.kid(*branch, "SwitchLabel"))
            .map(|label| {
                if ctx.flag(label, "Default") || ctx.flag(label, "PatternLabel") {
                    1
                } else {
                    ctx.kids(label).iter().filter(|kid| ctx.is_expression(**kid)).count()
                }
            })
            .sum();
        let inside = statements[switch as usize] - i64::from(ctx.is_statement(switch));
        if inside as f64 / labels as f64 >= level {
            out.push(hit(switch));
        }
    }
}

/// PMD counts every `if` down when it leaves it and only one without `else` up when it enters it, so that an
/// `if`-`else` hides the depth of what follows it.
pub fn avoid_deeply_nested_ifs(ctx: &Ctx, out: &mut Vec<Hit>) {
    let level = limit(ctx, DEPTH_LIMIT);
    let mut open: Vec<u32> = Vec::new();
    let mut depth = 0;
    let mut leave = |open: &mut Vec<u32>, depth: &mut i64, next: Option<u32>| {
        while let Some(last) = open.pop_if(|last| next.is_none_or(|next| ctx.tree.last[*last as usize] < next)) {
            if *depth == level {
                out.push(hit(last));
            }
            *depth -= 1;
        }
    };
    for &statement in ctx.all("IfStatement") {
        leave(&mut open, &mut depth, Some(statement));
        depth += i64::from(!ctx.flag(statement, "Else"));
        open.push(statement);
    }
    leave(&mut open, &mut depth, None);
}
