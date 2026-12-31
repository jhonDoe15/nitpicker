//! NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE: a parameter marked as possibly null that the method
//! still dereferences on every path that leaves it normally.
//!
//! As measured, "dereferences" is what the null patterns work out for calls, locking on the parameter included.
//! The mark is high priority for `@CheckForNull`, a nickname for it or `@Nonnull(when = MAYBE)`, medium for
//! JSR-305 or SpotBugs `@Nullable`; a plain `@Nullable` of another library says nothing. A parameter that is not
//! marked on the method inherits the mark of the method it overrides, one priority lower (so a `@Nullable` one is
//! not reported). Reported on the first line SpotBugs gives
//! the body, the first statement, or the first one inside it when that is a `try` block; a constructor's own line when it has no explicit constructor call. Constructors count, lambdas
//! do not.
use super::super::{Context, names, nulls, place};
use super::first_statement;
use crate::engine::source::{children, named_children};
use crate::java::helpers::constructor_call;
use crate::java::helpers::has_modifier;
use crate::java::types::model::flag;
use crate::java::types::scope::CHECK_FOR_NULL_NAMES;
use tree_sitter::Node;

pub const PATTERN: &str = "NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE";

const NULLABLE_NAMES: &[&str] = &["javax.annotation.Nullable", "edu.umd.cs.findbugs.annotations.Nullable"];

/// The priority of a mark written as the full names of annotations, if any of them is one SpotBugs reads.
fn priority_of(context: &Context, names: &[String]) -> Option<u8> {
    let high = names.iter().any(|name| {
        CHECK_FOR_NULL_NAMES.contains(&name.as_str())
            || context
                .resolver
                .index
                .get_seen(name)
                .is_some_and(|class| class.flags & flag::CHECK_FOR_NULL != 0)
    });
    if high {
        Some(1)
    } else {
        names
            .iter()
            .any(|name| NULLABLE_NAMES.contains(&name.as_str()))
            .then_some(2)
    }
}

/// Whether a parameter is written `@Nonnull(when = MAYBE)` of JSR-305.
fn maybe_nonnull(context: &Context, parameter: Node) -> bool {
    let Some(holder) = crate::java::helpers::modifiers(parameter) else {
        return false;
    };
    children(holder)
        .into_iter()
        .filter(|part| part.kind() == "annotation")
        .any(|annotation| {
            let name = annotation.child_by_field_name("name").map(|name| context.text(name));
            name.and_then(|name| context.resolver.class_name(parameter, name))
                .as_deref()
                == Some("javax.annotation.Nonnull")
                && annotation
                    .child_by_field_name("arguments")
                    .is_some_and(|pairs| context.text(pairs).contains("MAYBE"))
        })
}

/// The mark of the parameter at `at`: written on it, or else on the same parameter of a method it overrides.
fn mark(context: &Context, own: &str, declaration: Node, parameter: Node, at: usize) -> Option<u8> {
    if maybe_nonnull(context, parameter) {
        return Some(1);
    }
    if let Some(found) = priority_of(context, &context.resolver.annotation_names(parameter)) {
        return Some(found);
    }
    if declaration.kind() != "method_declaration"
        || has_modifier(declaration, "static")
        || has_modifier(declaration, "private")
    {
        return None;
    }
    let name = declaration.child_by_field_name("name").map(|name| context.text(name))?;
    let (erased, _, _) = context
        .resolver
        .parameters(declaration.child_by_field_name("parameters"));
    let index = context.resolver.index;
    let inherited = index.lineage(own).iter().find_map(|ancestor| {
        let info = index.get(ancestor)?;
        let above = info
            .methods
            .iter()
            .find(|method| method.name == name && method.parameters == erased && !method.is_static)?;
        priority_of(context, above.detail.parameter_annotations.get(at)?)
    });
    // A mark taken from the overridden method is one step less sure, and a medium one drops below what SpotBugs
    // reports.
    inherited.map(|found| found + 1).filter(|found| *found <= 2)
}

/// The line SpotBugs gives a method as a whole: the first one of its code, which for a body that opens with `try`
/// is the first statement inside it; a constructor without an explicit constructor call has the line of its name.
pub(super) fn first_line<'a>(declaration: Node<'a>, body: Node<'a>) -> Option<Node<'a>> {
    let first = first_statement(body)?;
    // A constructor that has no `this(...)` or `super(...)` begins with the implicit call to `super()`,
    // on the line of its name.
    if declaration.kind() == "constructor_declaration" && constructor_call(body).is_none() {
        return declaration.child_by_field_name("name");
    }
    if first.kind() == "try_statement" && first.child_by_field_name("resources").is_none() {
        return first
            .child_by_field_name("body")
            .and_then(first_statement)
            .or(Some(first));
    }
    Some(first)
}

pub fn marked_nullable<'a>(context: &Context<'a>, own: &str, declaration: Node<'a>) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let Some(body) = declaration.child_by_field_name("body") else {
        return;
    };
    let parameters = declaration
        .child_by_field_name("parameters")
        .map_or_default(named_children);
    let listed: Vec<Node> = parameters
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .collect();
    let marked: Vec<(usize, Node, u8)> = listed
        .iter()
        .enumerate()
        .filter_map(|(at, parameter)| {
            mark(context, own, declaration, *parameter, at).map(|found| (at, *parameter, found))
        })
        .collect();
    if marked.is_empty() {
        return;
    }
    let bits = nulls::dereferenced_parameters(context, own, declaration, true);
    let Some(first) = first_line(declaration, body) else {
        return;
    };
    let label = names::method(context, own, declaration, None);
    for (_, parameter, priority) in marked.into_iter().filter(|(at, ..)| *at < 64 && bits & (1 << at) != 0) {
        let name = parameter
            .child_by_field_name("name")
            .or_else(|| {
                named_children(parameter)
                    .into_iter()
                    .find(|part| part.kind() == "variable_declarator")
                    .and_then(|part| part.child_by_field_name("name"))
            })
            .map_or("?", |name| context.text(name));
        let message = format!("{name} must be non-null but is marked as nullable");
        context.report_listed(
            PATTERN,
            first,
            context.line(first),
            message,
            place::variable(&label, name),
            priority,
            vec![name.to_string()],
        );
    }
}
