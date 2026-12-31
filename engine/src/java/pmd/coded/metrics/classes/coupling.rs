//! PMD's `CouplingBetweenObjectsRule`: how many different types the declarations of a file name.
use super::grouped;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::metrics::{Limit, limit};
use crate::java::types::model::Type;
use std::collections::BTreeSet;

const THRESHOLD: Limit = ("threshold", 20);

pub fn coupling_between_objects(ctx: &Ctx, out: &mut Vec<Hit>) {
    let threshold = limit(ctx, THRESHOLD);
    let declarations = ctx.all_of(&[
        "MethodDeclaration",
        "LocalVariableDeclaration",
        "FormalParameter",
        "FieldDeclaration",
    ]);
    let is_in_interface = |node: u32| {
        let class = ctx.enclosing(node, &["ClassDeclaration"]);
        class.is_some_and(|class| ctx.flag(class, "Interface"))
    };
    let written = declarations
        .into_iter()
        .filter(|declaration| !is_in_interface(*declaration))
        .filter_map(|declaration| ctx.kids(declaration).iter().copied().find(|kid| ctx.type_node(*kid)));
    let types: BTreeSet<String> = written.filter_map(|written| coupled(ctx, written)).collect();
    let count = types.len() as i64;
    if count > threshold {
        out.extend(
            ctx.all("CompilationUnit")
                .iter()
                .map(|unit| hit_with(*unit, &[&grouped(count), &grouped(threshold)])),
        );
    }
}

/// What tells one coupled type from another; nothing for a primitive, a type of `java.lang` and the type around it.
fn coupled(ctx: &Ctx, written: u32) -> Option<String> {
    if ctx.is(written, "ArrayType") {
        let element = ctx.nth(written, 0)?;
        let depth = ctx.whole(written, "ArrayDepth").unwrap_or(0) as usize;
        return outside(ctx, element).map(|name| name + &"[]".repeat(depth));
    }
    let owner = ctx.enclosing_type(written).and_then(|owner| ctx.class_name(owner));
    let is_own = matches!(ctx.symbolic_type(written), Some(Type::Class(name, _)) if owner.as_ref() == Some(&name));
    if is_own { None } else { outside(ctx, written) }
}

/// A written type with its arguments, unless it is a primitive or a type of `java.lang`.
fn outside(ctx: &Ctx, written: u32) -> Option<String> {
    let index = ctx.machine.resolver.index;
    let is_language = |name: &str| index.get(name).is_some_and(|class| class.package == "java.lang");
    match ctx.symbolic_type(written) {
        _ if matches!(ctx.name(written), "PrimitiveType" | "VoidType") => None,
        Some(Type::Class(name, _)) if is_language(&name) => None,
        _ => Some(told_apart(ctx, written)),
    }
}

/// The text of a written type with each name as PMD resolves it: a class by its full name, a type variable by the
/// declaration that has it, and an unknown name as written.
fn told_apart(ctx: &Ctx, written: u32) -> String {
    let own = match ctx.symbolic_type(written) {
        Some(Type::Class(name, _)) => {
            ctx.outer_arguments(written, &name)
                .map_or_default(|around| around + ".")
                + &name
        }
        Some(Type::Variable(name)) => {
            let declares = |owner: &u32| {
                let parameters = ctx.kid(*owner, "TypeParameters").map_or_default(|list| ctx.kids(list));
                parameters.iter().any(|parameter| ctx.text(*parameter, "Name") == name)
            };
            format!("{name} of {:?}", ctx.ancestors(written).find(declares))
        }
        _ => {
            let end = ctx
                .kid(written, "TypeArguments")
                .map(|list| ctx.tree.nodes[list as usize].start);
            let node = &ctx.tree.nodes[written as usize];
            let name = &ctx.file.text[node.start..end.unwrap_or(node.end)];
            name.split_whitespace().collect()
        }
    };
    let arguments = ctx.kid(written, "TypeArguments").map_or_default(|list| ctx.kids(list));
    let arguments: Vec<String> = arguments.iter().map(|argument| argument_text(ctx, *argument)).collect();
    format!("{own}<{}>", arguments.join(","))
}

fn argument_text(ctx: &Ctx, argument: u32) -> String {
    match ctx.name(argument) {
        "WildcardType" => {
            let bound = ctx.kids(argument).iter().copied().find(|kid| ctx.type_node(*kid));
            let sign = if ctx.flag(argument, "LowerBound") {
                "super"
            } else {
                "extends"
            };
            let bound = bound.map(|bound| format!("? {sign} {}", argument_text(ctx, bound)));
            bound
                .filter(|text| text != "? extends java.lang.Object<>")
                .unwrap_or("?".to_string())
        }
        "ArrayType" => {
            let element = ctx
                .nth(argument, 0)
                .map_or_default(|element| argument_text(ctx, element));
            element + &"[]".repeat(ctx.whole(argument, "ArrayDepth").unwrap_or(0) as usize)
        }
        _ => told_apart(ctx, argument),
    }
}
