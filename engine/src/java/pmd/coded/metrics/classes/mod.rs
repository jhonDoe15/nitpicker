//! PMD's `GodClassRule` and `DataClassRule`: rules that weigh a class as a whole.
mod coupling;

pub use coupling::coupling_between_objects;

use super::cyclomatic::complexities;
use super::operations;
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::design::paths::{Symbol, camel_word, field_flags, getter_call, symbol};
use crate::java::pmd::coded::hit_with;
use crate::java::types::model::Type;
use std::collections::BTreeSet;

/// The complexity of all methods and constructors of a type.
fn weight(ctx: &Ctx, complexity: &[i64], declaration: u32) -> i64 {
    let each = operations(ctx, declaration);
    each.iter().map(|operation| complexity[*operation as usize]).sum()
}

pub fn god_class(ctx: &Ctx, out: &mut Vec<Hit>) {
    let complexity = complexities(ctx);
    for &class in ctx.all("ClassDeclaration") {
        let weight = weight(ctx, &complexity, class);
        if ctx.flag(class, "Interface") || weight < 47 {
            continue;
        }
        let foreign = ctx.below(class).filter(|node| is_foreign(ctx, *node)).count();
        let cohesion = cohesion(ctx, class);
        if foreign > 5 && cohesion < 1.0 / 3.0 {
            let args = [grouped(weight), percentage(cohesion), grouped(foreign as i64)];
            out.push(hit_with(class, &args.each_ref().map(String::as_str)));
        }
    }
}

/// PMD's `AtfdBaseVisitor`: a getter or setter called on something else, or a field of another object.
fn is_foreign(ctx: &Ctx, node: u32) -> bool {
    match ctx.name(node) {
        "MethodCall" => {
            let is_setter = || !ctx.arguments(node).is_empty() && camel_word(&ctx.method_name(node), "set");
            (getter_call(ctx, node) || is_setter())
                && ctx.qualifier(node).is_some_and(|on| !ctx.is(on, "ThisExpression"))
        }
        "FieldAccess" => {
            let on = ctx.nth(node, 0);
            !on.is_none_or(|on| matches!(ctx.name(on), "ThisExpression" | "SuperExpression"))
                && is_field_of_another(ctx, node)
        }
        _ => false,
    }
}

fn is_field_of_another(ctx: &Ctx, access: u32) -> bool {
    let own = ctx.enclosing_type(access);
    match symbol(ctx, access) {
        None => {
            let on = ctx.nth(access, 0).and_then(|on| ctx.type_of(on));
            ctx.text(access, "Name") == "length" && matches!(on, Some(Type::Array(_)))
        }
        Some(found) => {
            let is_static = field_flags(ctx, access).is_none_or(|(is_static, _)| is_static);
            let is_own = match found {
                Symbol::Declared(variable) => ctx.enclosing_type(variable) == own,
                Symbol::Field(class, _) => own.and_then(|own| ctx.class_name(own)) == Some(class),
            };
            !is_static && !is_own
        }
    }
}

/// The share of the pairs of methods that use a field of the class in common.
fn cohesion(ctx: &Ctx, class: u32) -> f64 {
    let methods = ctx.declarations(class, "MethodDeclaration");
    let used: Vec<BTreeSet<u32>> = methods
        .into_iter()
        .map(|method| own_fields(ctx, (class, method)))
        .collect();
    let pairs = used.len() * used.len().saturating_sub(1) / 2;
    let later = |at: usize| used[at + 1..].iter();
    let related: usize = used
        .iter()
        .enumerate()
        .map(|(at, fields)| later(at).filter(|other| !fields.is_disjoint(other)).count())
        .sum();
    if pairs == 0 { 0.0 } else { related as f64 / pairs as f64 }
}

fn own_fields(ctx: &Ctx, (class, method): (u32, u32)) -> BTreeSet<u32> {
    let is_named = |node: &u32| matches!(ctx.name(*node), "VariableAccess" | "FieldAccess");
    let variables = ctx
        .below(method)
        .filter(is_named)
        .filter_map(|access| ctx.usages().declaration(access));
    let is_own = |variable: &u32| {
        (ctx.flag(*variable, "Field") || ctx.parent(*variable).is_some_and(|owner| ctx.is(owner, "EnumConstant")))
            && ctx.enclosing_type(*variable) == Some(class)
    };
    variables.filter(is_own).collect()
}

pub fn data_class(ctx: &Ctx, out: &mut Vec<Hit>) {
    let complexity = complexities(ctx);
    for class in ctx.all_of(TYPE_DECLARATIONS) {
        if ctx.flag(class, "Interface") || ctx.is(class, "AnnotationTypeDeclaration") {
            continue;
        }
        let methods = ctx.declarations(class, "MethodDeclaration");
        let accessors = methods
            .iter()
            .filter(|method| ctx.is_getter_or_setter(**method))
            .count();
        let fields = ctx.declarations(class, "FieldDeclaration").into_iter();
        let public = fields.filter(|field| ctx.is_public(*field));
        let public: usize = public.map(|field| ctx.declared_variables(field).count()).sum();
        let (shown, logic) = (accessors + public, logic_share(ctx, &methods));
        let weight = weight(ctx, &complexity, class);
        if logic < 1.0 / 3.0 && (shown > 3 && weight < 31 || shown > 5 && weight < 47) {
            let name = ctx.text(class, "SimpleName");
            let counts = [public as i64, accessors as i64, weight].map(grouped);
            out.push(hit_with(
                class,
                &[&name, &percentage(logic), &counts[0], &counts[1], &counts[2]],
            ));
        }
    }
}

/// PMD's weight of a class: the share of its methods that are not private and do more than read or write a field.
fn logic_share(ctx: &Ctx, methods: &[u32]) -> f64 {
    let open = methods
        .iter()
        .filter(|method| ctx.text(**method, "Visibility") != "private");
    let (accessors, others): (Vec<&u32>, Vec<&u32>) = open.partition(|method| ctx.is_getter_or_setter(**method));
    let all = accessors.len() + others.len();
    if all == 0 {
        0.0
    } else {
        others.len() as f64 / all as f64
    }
}

/// A number as `java.text.MessageFormat` writes it.
pub fn grouped(count: i64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// PMD's `StringUtil.percentageString` with three decimals; Java rounds halves up.
fn percentage(share: f64) -> String {
    let thousandths = (100.0 * share * 1000.0).round() as i64;
    format!("{}.{:03}%", thousandths / 1000, thousandths % 1000)
}
