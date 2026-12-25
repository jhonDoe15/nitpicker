//! IsLoggableTagLength: `android.util.Log.isLoggable` with a tag that is longer than 23 bytes in UTF-8. Error Prone reports it
//! only in a compile for Android, so a plain Java run leaves it out. The tag is a constant, a `final` variable of the
//! enclosing class initialized with `Foo.class.getSimpleName()`, or that call itself.
use super::Context;
use super::call_match::{instance_on_exact_class, static_on_class};
use super::consts::{Const, constant};
use super::junit_init::enclosing_class;
use super::positions::{arguments, preferred, receiver};
use super::symbol_key::{declared_key, reference_key};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{named_children, parent, walk};
use crate::java::helpers::has_modifier;
use tree_sitter::Node;

const MAX_TAG_BYTES: usize = 23;

/// The initializer of the `final` variable that `name` refers to, searched in the nearest enclosing class only.
fn final_initializer<'t>(context: &Context<'t>, name: Node<'t>) -> Option<Node<'t>> {
    let wanted = reference_key(context, name)?;
    let class = enclosing_class(name)?;
    let mut found = None;
    walk(class, |part| {
        if found.is_some()
            || part.kind() != "variable_declarator"
            || !declared_key(context, part).is_some_and(|key| key == wanted)
        {
            return;
        }
        found = parent(part)
            .filter(|holder| has_modifier(*holder, "final"))
            .and(part.child_by_field_name("value"))
            .map(Some)
            .unwrap_or(None);
    });
    found
}

/// The simple name of the class in `Foo.class.getSimpleName()`.
fn simple_name_of_class_literal(context: &Context, tag: Node) -> Option<String> {
    if !instance_on_exact_class(context, tag, "java.lang.Class", &["getSimpleName"]) {
        return None;
    }
    let literal = receiver(tag).filter(|part| part.kind() == "class_literal")?;
    let written = named_children(literal)
        .into_iter()
        .find(|part| matches!(part.kind(), "type_identifier" | "scoped_type_identifier"))?;
    context
        .text(written)
        .rsplit('.')
        .next()
        .map(|name| name.trim().to_string())
}

pub fn is_loggable_tag_length(context: &Context, call: Node) {
    if call.tag() != "method_invocation"
        || !context.resolver.index.android_compatible
        || !static_on_class(context, call, "android.util.Log", &["isLoggable"])
    {
        return;
    }
    let Some(argument) = arguments(call).first().copied() else {
        return;
    };
    let too_long = |tag: &str| tag.len() > MAX_TAG_BYTES;
    let long = if let Some(Const::Str(tag)) = constant(context, argument) {
        too_long(&tag)
    } else {
        let tag = if argument.kind() == "identifier" {
            final_initializer(context, argument)
        } else {
            Some(argument)
        };
        tag.and_then(|tag| simple_name_of_class_literal(context, tag))
            .is_some_and(|name| too_long(&name))
    };
    if long {
        context.report(
            "IsLoggableTagLength",
            call,
            preferred(context, argument),
            "Log tag too long, cannot exceed 23 characters.",
        );
    }
}
