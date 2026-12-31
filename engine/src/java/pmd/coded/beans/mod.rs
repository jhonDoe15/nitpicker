//! Port of PMD's `InvalidJavaBean`: classes of some packages need a constructor without parameters, and a getter and
//! a setter of the right type for each field.
mod property;
pub mod types;

use super::Port;
use super::ctx::{Ctx, Hit};
use super::hit_saying;
use property::{Bean, properties};
use types::Types;

pub fn port(class: &str) -> Option<Port> {
    (class == "InvalidJavaBeanRule").then_some(invalid_java_bean as Port)
}

/// PMD's `isAnnotationPresent` for a Lombok annotation, also one that only an import on demand names.
fn has_lombok(ctx: &Ctx, owner: u32, simple: &str) -> bool {
    let is_lombok = |import: &u32| {
        ctx.flag(*import, "ImportOnDemand")
            && !ctx.flag(*import, "Static")
            && ctx.text(*import, "ImportedName") == "lombok"
    };
    ctx.annotation_present(owner, &format!("lombok.{simple}"))
        || ctx.annotation_present(owner, simple) && ctx.all("ImportDeclaration").iter().any(is_lombok)
}

/// PMD tests a declaration against a `Class` here and not against a name, which counts local classes too.
fn is_serializable(ctx: &Ctx, class: u32) -> bool {
    let index = &ctx.machine.resolver.index;
    ctx.class_name(class)
        .is_some_and(|name| index.is_subtype(&name, "java.io.Serializable"))
}

fn has_empty_constructor(ctx: &Ctx, class: u32) -> bool {
    let constructors = ctx.declarations(class, "ConstructorDeclaration");
    constructors.is_empty() || constructors.into_iter().any(|constructor| ctx.arity(constructor) == 0)
}

fn check_class(types: &Types, class: u32, out: &mut Vec<Hit>) {
    let ctx = types.ctx;
    let name = ctx.text(class, "SimpleName");
    if ctx.property_flag("ensureSerialization", false) && !is_serializable(ctx, class) {
        let message = format!("The bean ''{name}'' does not implement java.io.Serializable.");
        out.push(hit_saying(class, message));
    }
    if !has_empty_constructor(ctx, class) {
        let message = format!("The bean ''{name}'' is missing a no-arg constructor.");
        out.push(hit_saying(class, message));
    }
    if has_lombok(ctx, class, "Data") {
        return;
    }
    let bean = Bean {
        types,
        class,
        name,
        has_getters: has_lombok(ctx, class, "Getter"),
        has_setters: has_lombok(ctx, class, "Setter"),
    };
    for (name, property) in properties(types, class) {
        bean.check(&name, &property, out);
    }
}

pub fn invalid_java_bean(ctx: &Ctx, out: &mut Vec<Hit>) {
    let packages = ctx.property_list("packages", &["org.example.beans"]);
    let declaration = ctx.all("PackageDeclaration").first();
    let own = declaration.map_or_default(|declaration| ctx.text(*declaration, "Name"));
    if packages.is_empty() || packages.contains(&own) {
        let types = Types::new(ctx);
        for &class in ctx.all("ClassDeclaration") {
            check_class(&types, class, out);
        }
    }
}
