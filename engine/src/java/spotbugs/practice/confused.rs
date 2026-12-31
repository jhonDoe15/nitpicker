//! CI_CONFUSED_INHERITANCE, measured on test code: each `protected` field, static and constant ones included, of a
//! class whose class file is final: a class declared so or by Lombok, a record, an enum none of whose constants has a
//! body, and
//! since release 17 the body of an enum constant. Priority 3, on no line.
use super::super::{Context, lombok, names, place};
use crate::java::helpers::{class_body, declarators, has_modifier};
use tree_sitter::Node;

pub const PATTERN: &str = "CI_CONFUSED_INHERITANCE";
const SEALED_ENUMS_SINCE: u32 = 17;

pub fn is_final(context: &Context, class: Node) -> bool {
    match class.kind() {
        "class_declaration" => {
            let sealed = |name: &&str| lombok::annotated(context, class, name);
            has_modifier(class, "final") || ["UtilityClass", "Value"].iter().any(sealed)
        }
        "record_declaration" => true,
        "enum_constant" => context.resolver.index.source_level >= SEALED_ENUMS_SINCE,
        "enum_declaration" => !class_body(class).is_some_and(|body| {
            let constants = place::members(body).into_iter();
            constants
                .filter(|member| member.kind() == "enum_constant")
                .any(|constant| class_body(constant).is_some())
        }),
        _ => false,
    }
}

pub fn check(context: &Context, own: &str, class: Node) {
    if !context.wants(&[PATTERN]) || !is_final(context, class) {
        return;
    }
    let binary = names::binary(context, own);
    let members = class_body(class).map_or_default(place::members);
    for member in members
        .into_iter()
        .filter(|member| member.kind() == "field_declaration" && has_modifier(*member, "protected"))
    {
        for name in declarators(member)
            .into_iter()
            .filter_map(|declarator| declarator.child_by_field_name("name"))
        {
            let field = format!("{binary}.{}", context.text(name));
            context.report_listed(
                PATTERN,
                member,
                0,
                format!("Class {binary} is final but declares protected field {field}"),
                format!("member:{field}"),
                3,
                vec![binary.clone(), field.clone()],
            );
        }
    }
}
