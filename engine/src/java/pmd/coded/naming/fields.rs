//! Naming conventions for fields and enum constants.
use super::{CAMEL_CASE, Convention};
use crate::java::pmd::coded::ctx::{Ctx, Hit};

const CONSTANT_CASE: &str = "[A-Z][A-Z_0-9]*";
const EXCLUDED: &[&str] = &["serialVersionUID", "serialPersistentFields"];

pub fn field_naming_conventions(ctx: &Ctx, out: &mut Vec<Hit>) {
    let excluded = ctx.property_list("exclusions", EXCLUDED);
    for &field in ctx.all("FieldDeclaration") {
        let convention = convention(ctx, field);
        for variable in ctx.declared_variables(field) {
            let name = ctx.text(variable, "Name");
            if !excluded.contains(&name) {
                out.extend(convention.check(ctx, variable, &name));
            }
        }
    }
    let convention = Convention {
        property: "enumConstantPattern",
        default: CONSTANT_CASE,
        kind: "enum constant",
    };
    for &constant in ctx.all("EnumConstant") {
        let name = ctx
            .kid(constant, "VariableId")
            .map_or_default(|id| ctx.text(id, "Name"));
        out.extend(convention.check(ctx, constant, &name));
    }
}

/// `@UtilityClass` makes a field static for its pattern, but not for the kind the message names.
fn convention(ctx: &Ctx, field: u32) -> Convention {
    let (is_final, is_static) = (ctx.has_modifier(field, "final"), ctx.has_modifier(field, "static"));
    let owner = ctx.enclosing_type(field);
    let in_utility_class =
        || owner.is_some_and(|owner| ctx.annotation_present(owner, "lombok.experimental.UtilityClass"));
    let is_public = ctx.is_public(field);
    let (property, default) = match (is_final, is_static || in_utility_class()) {
        (true, true) if is_public => ("publicConstantPattern", CONSTANT_CASE),
        (true, true) => ("constantPattern", CONSTANT_CASE),
        (true, false) => ("finalFieldPattern", CAMEL_CASE),
        (false, true) => ("staticFieldPattern", CAMEL_CASE),
        (false, false) => ("defaultFieldPattern", CAMEL_CASE),
    };
    let kind = match (is_final, is_static) {
        (true, true) if is_public => "public constant",
        (true, true) => "constant",
        (true, false) => "final field",
        (false, true) => "static field",
        (false, false) => "field",
    };
    Convention {
        property,
        default,
        kind,
    }
}
