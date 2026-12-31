//! UI_INHERITANCE_UNSAFE_GETRESOURCE, measured on test code: the first `getClass().getResource(x)` or
//! `getResourceAsStream` on the object's own class in a class that is public in its class file and not final. A
//! subclass anywhere below decides the priority: 1 with one in another package, 2 with one in the same package. With
//! no subclass, or when that first call asks for a constant name that starts with `/`, it is 3. Once per class.
//!
//! The hardened engine passes over a lookup of a constant name that starts with `/`, which finds the same file for
//! every subclass, and judges the first other one.
use super::super::attributes::compiled_public;
use super::super::dumb::numbers::values::text_on_all_paths;
use super::super::idioms::Compiled;
use super::super::observed::local_values;
use super::super::taint::lines::line;
use super::super::{Context, hardened, names, place};
use super::confused::is_final;
use crate::java::helpers::arguments;
use crate::java::types::expr::{Binding, unwrap};
use tree_sitter::Node;

pub const PATTERN: &str = "UI_INHERITANCE_UNSAFE_GETRESOURCE";
const LOOKUPS: &[&str] = &["getResource", "getResourceAsStream"];

fn named(context: &Context, node: Node, wanted: &[&str]) -> bool {
    let name = node.child_by_field_name("name");
    node.kind() == "method_invocation" && name.is_some_and(|name| wanted.contains(&context.text(name)))
}

/// Whether a value is the object a method runs on, `this` or `Own.this`.
fn itself(context: &Context, own: &str, value: Node) -> bool {
    let value = unwrap(value);
    let outer = value
        .child_by_field_name("object")
        .filter(|_| value.kind() == "field_access");
    value.kind() == "this"
        || outer.is_some_and(|outer| {
            value
                .child_by_field_name("field")
                .is_some_and(|field| field.kind() == "this")
                && context.resolver.class_name(outer, context.text(outer)).as_deref() == Some(own)
        })
}

/// Whether a value is the class of `this`, straight or through a local that holds nothing else.
fn own_class(context: &Context, own: &str, value: Node, through: bool) -> bool {
    let value = unwrap(value);
    match value.kind() {
        "method_invocation" => {
            named(context, value, &["getClass"])
                && arguments(value).is_empty()
                && value
                    .child_by_field_name("object")
                    .is_none_or(|object| itself(context, own, object))
        }
        "cast_expression" => value
            .child_by_field_name("value")
            .is_some_and(|inner| own_class(context, own, inner, through)),
        "identifier" if through => {
            let name = context.text(value);
            let local = matches!(context.resolver.binding(value, name), Some(Binding::Local(_)));
            let held = local_values(context, value, name);
            local && !held.is_empty() && held.iter().all(|held| own_class(context, own, *held, false))
        }
        _ => false,
    }
}

fn rooted(context: &Context, value: Node) -> bool {
    let constant = text_on_all_paths(context, value);
    constant.is_some_and(|text| text.starts_with('/'))
}

/// The priority the subclasses in the run's sources give, if any is below the class.
fn subclassed(context: &Context, own: &str) -> Option<u8> {
    let index = context.resolver.index;
    let package = names::package_of(&names::binary(context, own)).to_string();
    let below = index.subclasses_in_sources(own);
    let elsewhere = |class: &String| names::package_of(&names::binary(context, class)) != package;
    match below.iter().any(elsewhere) {
        true => Some(1),
        false => (!below.is_empty()).then_some(2),
    }
}

pub fn check(context: &Context, own: &str, class: Node, methods: &[Compiled]) {
    if !context.wants(&[PATTERN])
        || !matches!(class.kind(), "class_declaration" | "enum_declaration")
        || is_final(context, class)
        || !context.file.text.contains(LOOKUPS[0])
    {
        return;
    }
    let index = context.resolver.index;
    if !index.get(own).is_some_and(|info| compiled_public(index, info)) {
        return;
    }
    let fixed = |lookup: Node| arguments(lookup).first().is_none_or(|name| rooted(context, *name));
    let first = methods.iter().find_map(|method| {
        let lookup = method.nodes.iter().copied().find(|node| {
            named(context, *node, LOOKUPS)
                && node
                    .child_by_field_name("object")
                    .is_some_and(|object| own_class(context, own, object, true))
                && !(hardened() && fixed(*node))
        });
        lookup.map(|lookup| (method, lookup))
    });
    let Some((method, lookup)) = first else { return };
    let below = (!fixed(lookup)).then(|| subclassed(context, own)).flatten();
    let priority = below.unwrap_or(3);
    let label = &method.label;
    context.report_listed(
        PATTERN,
        lookup,
        line(context, lookup),
        format!("Usage of GetResource in {label} may be unsafe if class is extended"),
        place::function(label),
        priority,
        vec![label.clone()],
    );
}
