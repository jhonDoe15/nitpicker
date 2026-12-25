//! ParcelableCreator: a non-abstract class whose own `implements` clause names `android.os.Parcelable` and that declares
//! no public static field typed as a `Parcelable.Creator` for itself. Error Prone reports it only in a compile for
//! Android. Only the fields the class declares count (an inherited `CREATOR` does not), whatever their name; a raw
//! `Creator` or one of a supertype of the class is fine, a `Creator<? extends X>` counts when the class is an `X`.
use super::Context;
use super::nodes::class_position;
use crate::engine::nodes::java_kinds::Tag;
use crate::java::helpers::has_modifier;
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

const PARCELABLE: &str = "android.os.Parcelable";
const CREATOR: &str = "android.os.Parcelable.Creator";

pub fn parcelable_creator(context: &Context, class: Node) {
    if !matches!(
        class.tag(),
        "class_declaration" | "enum_declaration" | "record_declaration"
    ) || !context.resolver.index.android_compatible
        || has_modifier(class, "abstract")
    {
        return;
    }
    let index = context.resolver.index;
    let Some(name) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let Some(info) = index.get(name) else { return };
    if !info.interfaces.iter().any(|parent| parent == PARCELABLE) {
        return;
    }
    let counts = |field: &crate::java::types::model::Field| {
        let open = flag::PUBLIC | flag::STATIC;
        if field.flags & open != open || !index.is_subtype(&field.kind.name(), CREATOR) {
            return false;
        }
        match index
            .arguments_as(&field.generic, CREATOR)
            .and_then(|given| given.into_iter().next())
        {
            Some(Type::Class(argument, _)) => index.is_subtype(name, &argument),
            Some(Type::Bounded(_, bound)) => index.is_subtype(name, &bound.name()),
            _ => true,
        }
    };
    if info.fields.iter().any(counts) {
        return;
    }
    context.report(
        "ParcelableCreator",
        class,
        class_position(class),
        "Detects classes which implement Parcelable but don't have CREATOR",
    );
}
