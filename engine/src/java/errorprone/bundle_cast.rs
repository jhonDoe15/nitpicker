//! BundleDeserializationCast: a cast of `android.os.Bundle.getSerializable(..)` to a type that a `Bundle` may hand
//! back as another class of the same family (a `Map`, `CharSequence`, `List` or `SparseArray` other than the ones
//! `Parcel` keeps, or an array of `CharSequence` subclasses). Error Prone 2.50.0 reports it only in a compile for Android.
use super::Context;
use super::call_match::instance_on_exact_class;
use super::unsafe_wildcard_rule::printed;
use crate::engine::nodes::java_kinds::Tag;
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

const CHECK: &str = "BundleDeserializationCast";

enum Verdict {
    Fine,
    Report(&'static str),
    Unsure,
}

/// A member class of a generic class that is not static: javac prints it with its outer class's arguments.
fn inner_of_generic(context: &Context, name: &str) -> bool {
    let index = context.resolver.index;
    let Some(info) = index.get(name) else { return true };
    let implicitly_static = info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0;
    !implicitly_static
        && name.rsplit_once('.').is_some_and(|(outer, _)| {
            index
                .get(outer)
                .is_some_and(|outer| !outer.type_parameters.is_empty() || inner_of_generic(context, &outer.name))
        })
}

/// Whether javac prints every class the type mentions the way the engine does: no local class, which javac names
/// without its package and outer classes, and no member class of a generic class, which javac prints with the outer
/// class's arguments.
fn printable(context: &Context, kind: &Type) -> bool {
    match kind {
        Type::Class(name, arguments) => {
            let local = name
                .split('.')
                .any(|part| part.starts_with(|first: char| first.is_ascii_digit()));
            !local
                && known(context, name)
                && !inner_of_generic(context, name)
                && arguments.iter().all(|argument| printable(context, argument))
        }
        Type::Array(element) | Type::Bounded(_, element) => printable(context, element),
        Type::Primitive(_) | Type::Variable(_) | Type::Wildcard => true,
        Type::Null => false,
    }
}

fn known(context: &Context, name: &str) -> bool {
    context.resolver.index.has(name)
}

fn class_verdict(context: &Context, erased: &str) -> Verdict {
    let index = context.resolver.index;
    if !known(context, erased) {
        return Verdict::Unsure;
    }
    let below = |of: &str| index.is_subtype(erased, of);
    if erased == "java.lang.String" {
        Verdict::Fine
    } else if below("java.util.Map") {
        if matches!(erased, "java.util.Map" | "java.util.HashMap") {
            Verdict::Fine
        } else {
            Verdict::Report("Map")
        }
    } else if below("android.os.Parcelable") {
        Verdict::Fine
    } else if below("java.lang.CharSequence") {
        if erased == "java.lang.CharSequence" {
            Verdict::Fine
        } else {
            Verdict::Report("CharSequence")
        }
    } else if below("java.util.List") {
        if matches!(erased, "java.util.List" | "java.util.ArrayList") {
            Verdict::Fine
        } else {
            Verdict::Report("List")
        }
    } else if below("android.util.SparseArray") {
        if erased == "android.util.SparseArray" {
            Verdict::Fine
        } else {
            Verdict::Report("SparseArray")
        }
    } else {
        Verdict::Fine
    }
}

fn verdict(context: &Context, written: Node, bound: &Type) -> Verdict {
    match bound {
        Type::Primitive(_) => Verdict::Fine,
        Type::Class(name, _) if name.contains('&') => Verdict::Unsure,
        Type::Class(..) => class_verdict(context, &bound.erased().name()),
        Type::Array(element) => match element.as_ref() {
            Type::Class(name, _) if name.contains('&') || !known(context, name) => Verdict::Unsure,
            Type::Class(name, _) => {
                let variable = matches!(
                    context.resolver.written(written, true),
                    Some(Type::Array(own)) if matches!(*own, Type::Variable(_))
                );
                let index = context.resolver.index;
                let char_sequence = index.is_subtype(name, "java.lang.CharSequence")
                    && !matches!(name.as_str(), "java.lang.CharSequence" | "java.lang.String");
                if variable && index.is_subtype(name, "java.lang.CharSequence") {
                    Verdict::Unsure
                } else if char_sequence {
                    Verdict::Report("CharSequence[]")
                } else {
                    Verdict::Fine
                }
            }
            _ => Verdict::Fine,
        },
        _ => Verdict::Unsure,
    }
}

fn mentions_annotation(node: Node) -> bool {
    let mut found = false;
    crate::engine::source::walk(node, |part| {
        found |= matches!(part.kind(), "annotation" | "marker_annotation");
    });
    found
}

pub fn bundle_deserialization_cast(context: &Context, node: Node) {
    if node.tag() != "cast_expression" || !context.resolver.index.android_compatible {
        return;
    }
    let (Some(written), Some(value)) = (node.child_by_field_name("type"), node.child_by_field_name("value")) else {
        return;
    };
    if !instance_on_exact_class(context, value, "android.os.Bundle", &["getSerializable"]) {
        return;
    }
    let types: Vec<Node> = crate::engine::source::named_children(node)
        .into_iter()
        .filter(|part| part.id() != value.id())
        .collect();
    let Some(bound) = context.resolver.written(written, false) else {
        context.hand_back(CHECK, node);
        return;
    };
    let family = match verdict(context, written, &bound) {
        Verdict::Fine if types.len() == 1 => return,
        Verdict::Report(family) if types.len() == 1 => family,
        _ => {
            context.hand_back(CHECK, node);
            return;
        }
    };
    let kept = context
        .resolver
        .printing()
        .written(written, true)
        .filter(|kind| printable(context, kind));
    let Some(shown) = kept
        .and_then(|kind| printed(&kind))
        .filter(|_| !mentions_annotation(written))
    else {
        context.hand_back(CHECK, node);
        return;
    };
    let message = format!(
        "When serialized in Bundle, {shown} may be transformed into an arbitrary subclass of {family}. Please cast to {family}."
    );
    context.report(CHECK, node, node.start_byte(), &message);
}
