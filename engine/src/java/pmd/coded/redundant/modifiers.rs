//! Modifiers that the declaration already has without writing them.
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::message::signature;

/// `JModifier` in declaration order, which is the order PMD lists a set of them in.
const ORDER: &[&str] = &[
    "public",
    "protected",
    "private",
    "sealed",
    "non-sealed",
    "abstract",
    "static",
    "final",
    "synchronized",
    "native",
    "default",
    "strictfp",
    "transient",
    "volatile",
];

fn explicit(ctx: &Ctx, owner: u32, modifier: &str) -> bool {
    ctx.modifiers(owner, "ExplicitModifiers")
        .iter()
        .any(|written| written == modifier)
}

fn enclosing_type(ctx: &Ctx, member: u32) -> Option<u32> {
    ctx.enclosing(member, TYPE_DECLARATIONS)
}

fn in_interface(ctx: &Ctx, member: u32) -> bool {
    enclosing_type(ctx, member).is_some_and(|owner| ctx.flag(owner, "Interface"))
}

fn kind(ctx: &Ctx, node: u32) -> &'static str {
    match ctx.name(node) {
        "ClassDeclaration" if ctx.flag(node, "Interface") => "interface",
        "AnnotationTypeDeclaration" => "annotation",
        "EnumDeclaration" => "enum",
        "RecordDeclaration" => "record",
        "MethodDeclaration" => "method",
        "ConstructorDeclaration" => "constructor",
        "FieldDeclaration" => "field",
        "Resource" => "resource specification",
        _ => "class",
    }
}

fn first_variable(ctx: &Ctx, declaration: u32) -> Option<u32> {
    ctx.kid(declaration, "VariableDeclarator")
        .and_then(|declarator| ctx.kid(declarator, "VariableId"))
}

fn node_name(ctx: &Ctx, node: u32) -> String {
    match ctx.name(node) {
        "MethodDeclaration" => ctx.text(node, "Name"),
        "ConstructorDeclaration" => signature(ctx, node),
        "FieldDeclaration" => first_variable(ctx, node)
            .map(|id| ctx.text(id, "Name"))
            .unwrap_or_default(),
        "Resource" => ctx
            .kid(node, "LocalVariableDeclaration")
            .and_then(|declaration| first_variable(ctx, declaration))
            .map(|id| ctx.text(id, "Name"))
            .unwrap_or_default(),
        _ => ctx.text(node, "SimpleName"),
    }
}

fn report(ctx: &Ctx, node: u32, modifiers: &[&str], explanation: &str, out: &mut Vec<Hit>) {
    if modifiers.is_empty() {
        return;
    }
    let mut sorted: Vec<&str> = ORDER
        .iter()
        .copied()
        .filter(|modifier| modifiers.contains(modifier))
        .collect();
    sorted.dedup();
    let listed = format!("{} '{}'", if sorted.len() > 1 { "s" } else { "" }, sorted.join(" "));
    let explained = if explanation.is_empty() {
        String::new()
    } else {
        format!(": {explanation}")
    };
    out.push(hit_with(
        node,
        &[&listed, kind(ctx, node), &node_name(ctx, node), &explained],
    ));
}

fn in_interface_type(ctx: &Ctx, member: u32, unnecessary: &[&str], out: &mut Vec<Hit>) {
    let Some(parent) = enclosing_type(ctx, member).filter(|owner| ctx.flag(*owner, "Interface")) else {
        return;
    };
    let written: Vec<&str> = unnecessary
        .iter()
        .copied()
        .filter(|modifier| explicit(ctx, member, modifier))
        .collect();
    let explanation = format!("the {} is declared in an {} type", kind(ctx, member), kind(ctx, parent));
    report(ctx, member, &written, &explanation, out);
}

fn type_declaration(ctx: &Ctx, node: u32, out: &mut Vec<Hit>) {
    match ctx.name(node) {
        "EnumDeclaration" => {
            if explicit(ctx, node, "public") {
                in_interface_type(ctx, node, &["public"], out);
            }
            if explicit(ctx, node, "static") {
                report(ctx, node, &["static"], "nested enums are implicitly static", out);
            }
        }
        "AnnotationTypeDeclaration" => {
            if explicit(ctx, node, "abstract") {
                report(
                    ctx,
                    node,
                    &["abstract"],
                    "annotations types are implicitly abstract",
                    out,
                );
            }
            if !ctx.flag(node, "Nested") {
                return;
            }
            in_interface_type(ctx, node, &["public"], out);
            if explicit(ctx, node, "static") {
                report(
                    ctx,
                    node,
                    &["static"],
                    "nested annotation types are implicitly static",
                    out,
                );
            }
        }
        "ClassDeclaration" => {
            let interface = ctx.flag(node, "Interface");
            if interface && explicit(ctx, node, "abstract") {
                report(ctx, node, &["abstract"], "interface types are implicitly abstract", out);
            }
            if !ctx.flag(node, "Nested") {
                return;
            }
            in_interface_type(ctx, node, &["public", "static"], out);
            if explicit(ctx, node, "static") && interface && !in_interface(ctx, node) {
                report(ctx, node, &["static"], "member interfaces are implicitly static", out);
            }
        }
        "RecordDeclaration" => {
            if explicit(ctx, node, "static") {
                report(ctx, node, &["static"], "records are implicitly static", out);
            }
            if explicit(ctx, node, "final") {
                report(ctx, node, &["final"], "records are implicitly final", out);
            }
        }
        _ => {}
    }
}

fn method(ctx: &Ctx, node: u32, out: &mut Vec<Hit>) {
    in_interface_type(ctx, node, &["public", "abstract"], out);
    if !explicit(ctx, node, "final") || ctx.annotation_present(node, "java.lang.SafeVarargs") {
        return;
    }
    if ctx.has_modifier(node, "private") {
        report(ctx, node, &["final"], "private methods cannot be overridden", out);
        return;
    }
    let Some(owner) = enclosing_type(ctx, node) else { return };
    if ctx.is(owner, "AnonymousClassDeclaration") {
        report(ctx, node, &["final"], "an anonymous class cannot be extended", out);
    } else if ctx.flag(owner, "Final") {
        report(ctx, node, &["final"], "the method is already in a final class", out);
    }
}

pub fn unnecessary_modifier(ctx: &Ctx, out: &mut Vec<Hit>) {
    let names = [
        "ClassDeclaration",
        "EnumDeclaration",
        "AnnotationTypeDeclaration",
        "RecordDeclaration",
        "MethodDeclaration",
        "Resource",
        "FieldDeclaration",
        "ConstructorDeclaration",
    ];
    let mut nodes: Vec<u32> = names.iter().flat_map(|name| ctx.all(name).iter().copied()).collect();
    nodes.sort_unstable();
    for node in nodes {
        match ctx.name(node) {
            "MethodDeclaration" => method(ctx, node, out),
            "Resource" => {
                let declaration = ctx.kid(node, "LocalVariableDeclaration");
                if !ctx.flag(node, "ConciseResource") && declaration.is_some_and(|at| explicit(ctx, at, "final")) {
                    report(
                        ctx,
                        node,
                        &["final"],
                        "resource specifications are implicitly final",
                        out,
                    );
                }
            }
            "FieldDeclaration" => in_interface_type(ctx, node, &["public", "static", "final"], out),
            "ConstructorDeclaration" => {
                let in_enum = enclosing_type(ctx, node).is_some_and(|owner| ctx.is(owner, "EnumDeclaration"));
                if in_enum && explicit(ctx, node, "private") {
                    report(ctx, node, &["private"], "enum constructors are implicitly private", out);
                }
            }
            _ => type_declaration(ctx, node, out),
        }
    }
}
