//! MislabeledAndroidString: `android.R.string.yes` and `android.R.string.no`, whose texts are "OK" and "Cancel". Error
//! Prone 2.50.0 reports a field read written as a member select, only in a compile for Android.
use super::Context;
use super::fixes::Fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

const CHECK: &str = "MislabeledAndroidString";
const R_STRING: &str = "android.R.string";

fn meaning(name: &str) -> &'static str {
    match name {
        "yes" => "Yes",
        "no" => "No",
        "ok" => "OK",
        _ => "Cancel",
    }
}

/// The class a member select reads its field through: the qualifier's type, or the class it names.
fn qualifier_class(context: &Context, object: Node) -> Option<String> {
    if let Some(kind) = context.resolver.type_of(object) {
        return match kind {
            Type::Class(..) | Type::Variable(_) => Some(kind.erased().name()),
            _ => None,
        };
    }
    let written: String = context.text(object).split_whitespace().collect();
    context
        .resolver
        .class_name(object, &written)
        .filter(|name| context.resolver.index.has(name))
}

pub fn mislabeled_android_string(context: &Context, node: Node) {
    if node.tag() != "field_access" || !context.resolver.index.android_compatible {
        return;
    }
    let (Some(object), Some(field)) = (node.child_by_field_name("object"), node.child_by_field_name("field")) else {
        return;
    };
    let misleading = context.text(field);
    let preferred = match misleading {
        "yes" => "ok",
        "no" => "cancel",
        _ => return,
    };
    let Some(class) = qualifier_class(context, object) else {
        context.hand_back(CHECK, node);
        return;
    };
    let Some((owner, found)) = context.resolver.index.field(&class, misleading) else {
        return;
    };
    if owner.name != R_STRING || found.flags & flag::STATIC == 0 {
        return;
    }
    let message = format!(
        "{R_STRING}.{misleading} is not \"{}\" but \"{}\"; prefer {R_STRING}.{preferred} for clarity",
        meaning(misleading),
        meaning(preferred)
    );
    let fix = Fix::replace(
        node.start_byte(),
        node.end_byte(),
        format!("{}.{preferred}", context.text(object)),
    );
    let dot = crate::engine::source::children(node)
        .into_iter()
        .find(|part| part.kind() == ".")
        .map_or(field.start_byte(), |dot| dot.start_byte());
    context.report_fixed(CHECK, node, dot, &message, &[fix]);
}
