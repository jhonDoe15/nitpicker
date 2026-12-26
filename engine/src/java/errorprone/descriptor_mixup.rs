//! MixedDescriptors: a field number of one proto passed to the `Descriptor` of another.
use super::Context;
use super::call_match::static_on_class;
use super::positions::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

const MESSAGE_TYPE: &str = "com.google.protobuf.Message";

/// The class that declares the field a name or a field access stands for.
fn field_owner(context: &Context, argument: Node) -> Option<String> {
    let (owner, name) = match argument.kind() {
        "identifier" => match context.resolver.binding(argument, context.text(argument))? {
            Binding::Field(_, info, field) => {
                return (field.name == context.text(argument)).then_some(info.name.clone());
            }
            Binding::Local(_) => return None,
        },
        "field_access" => {
            let object = argument.child_by_field_name("object")?;
            let owner = match context.resolver.receiver(object)? {
                Receiver::Value(kind) => kind.erased().name(),
                Receiver::Static(owner) => owner,
            };
            (owner, context.text(argument.child_by_field_name("field")?).to_string())
        }
        _ => return None,
    };
    context
        .resolver
        .index
        .field(&owner, &name)
        .map(|(info, _)| info.name.clone())
}

fn proto_type(context: &Context, owner: Option<String>) -> Option<String> {
    owner.filter(|class| context.resolver.index.is_subtype(class, MESSAGE_TYPE))
}

fn considered(context: &Context, class: &str) -> bool {
    let package = context
        .resolver
        .index
        .get(class)
        .map_or_default(|info| info.package.clone());
    !(package.contains(".proto1api") || package.contains(".proto2api"))
}

pub fn mixed_descriptors(context: &Context, call: Node) {
    if call.tag() != "method_invocation"
        || call
            .child_by_field_name("name")
            .is_none_or(|name| context.text(name) != "findFieldByNumber")
    {
        return;
    }
    let index = context.resolver.index;
    let is_descriptor_call = context.resolver.resolve_call(call).is_some_and(|resolved| {
        let owner = resolved.receiver.erased().name();
        !resolved.method.is_static && index.is_subtype(&owner, "com.google.protobuf.Descriptors.Descriptor")
    });
    let receiver = call.child_by_field_name("object").filter(|_| is_descriptor_call);
    let Some(receiver) = receiver.filter(|receiver| receiver.kind() == "method_invocation") else {
        return;
    };
    let Some(inner) = context.resolver.resolve_call(receiver) else {
        return;
    };
    let is_getter = inner.method.is_static && inner.method.name == "getDescriptor";
    if !is_getter || !on_message(context, receiver, &inner.declaring) {
        return;
    }
    let [argument] = arguments(call)[..] else { return };
    let simple = match argument.kind() {
        "identifier" => context.text(argument).to_string(),
        "field_access" => argument
            .child_by_field_name("field")
            .map_or_default(|name| context.text(name).to_string()),
        _ => return,
    };
    if !simple.ends_with("_FIELD_NUMBER") {
        return;
    }
    let from_argument = proto_type(context, field_owner(context, argument)).filter(|class| considered(context, class));
    let from_receiver = proto_type(context, Some(inner.declaring)).filter(|class| considered(context, class));
    if let (Some(a), Some(b)) = (from_argument, from_receiver)
        && a != b
    {
        context.report_fixed(
            "MixedDescriptors",
            call,
            preferred(context, call),
            "The field number passed into #findFieldByNumber belongs to a different proto to the Descriptor.",
            &[],
        );
    }
}

/// Whether `getDescriptor()` is called on a generated message class.
fn on_message(context: &Context, call: Node, declaring: &str) -> bool {
    let is_message = |name: &str| context.resolver.index.is_subtype(name, MESSAGE_TYPE);
    let Some(object) = call.child_by_field_name("object") else {
        return static_on_class(context, call, declaring, &["getDescriptor"]);
    };
    matches!(context.resolver.receiver(object), Some(Receiver::Static(owner)) if is_message(&owner))
        || matches!(context.resolver.type_of(object), Some(Type::Class(name, _)) if is_message(&name))
}
