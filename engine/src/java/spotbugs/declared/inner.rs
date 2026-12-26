//! SIC_INNER_SHOULD_BE_STATIC rebuilt from what SpotBugs 4.9.8 reports on test code: a member class that is not
//! static and keeps the field for its outer instance (`this$0`) without any of its code using it, its constructors
//! included. Priority 2, on the first line of the class. javac leaves that field out since release 18 unless the
//! class is serializable, so from release 18 only serializable classes are reported. Not reported when the class
//! around it is itself an inner class or declares type parameters, when its superclass is declared inside another
//! class (static or not), nor when a class of the run extends it.
//! The anonymous and constructor-only shapes (`_ANON`, `_NEEDS_THIS`) are priority 3, which the runs hide.
use super::super::classes::lines;
use super::super::idioms::outer_this::uses_outer_anywhere;
use super::super::{Context, names, place};
use crate::engine::source::{children, parent};
use crate::java::javac::instance_around;
use tree_sitter::Node;

pub const PATTERN: &str = "SIC_INNER_SHOULD_BE_STATIC";
const OMITTED_SINCE: u32 = 18;

fn generic(class: Node) -> bool {
    class.child_by_field_name("type_parameters").is_some()
        || children(class).iter().any(|part| part.kind() == "type_parameters")
}

/// Whether the superclass is declared inside another class, static or not.
fn nested_superclass(context: &Context, own: &str) -> bool {
    let index = context.resolver.index;
    let Some(above) = index.get(own).and_then(|info| info.superclass.clone()) else {
        return false;
    };
    context
        .classes
        .get(&above)
        .is_some_and(|declaration| parent(*declaration).is_some_and(|holder| holder.kind() != "program"))
        || names::binary(context, &above).contains('$')
}

pub fn check(context: &Context, own: &str, class: Node) {
    if !context.wants(&[PATTERN]) || class.kind() != "class_declaration" {
        return;
    }
    if !parent(class).is_some_and(|holder| matches!(holder.kind(), "class_body" | "enum_body_declarations")) {
        return;
    }
    let resolver = context.resolver;
    let index = resolver.index;
    let Some(outer) = instance_around(resolver, class) else {
        return;
    };
    let Some(around) = context.classes.get(&outer).copied() else {
        return;
    };
    if instance_around(resolver, around).is_some() || generic(around) {
        return;
    }
    if index.source_level >= OMITTED_SINCE && !index.is_subtype(own, "java.io.Serializable") {
        return;
    }
    if index.extended_in_sources(own) || nested_superclass(context, own) || uses_outer_anywhere(context, own, class) {
        return;
    }
    let Some(body) = class.child_by_field_name("body") else {
        return;
    };
    let members = place::members(body);
    let line = lines::class_first(context, own, class, &members).unwrap_or_else(|| context.line(class));
    let binary = names::binary(context, own);
    let message = format!("Should {binary} be a _static_ inner class?");
    context.report_listed(
        PATTERN,
        class,
        line,
        message,
        place::class(context, own),
        2,
        vec![binary],
    );
}
