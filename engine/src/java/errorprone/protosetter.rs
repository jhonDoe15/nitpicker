//! AvoidValueSetter.
use super::Context;
use super::fixes::Fix;
use super::nodes::position;
use super::statics::qualify_class;
use super::timeunit::integer_value;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::named_children;
use crate::java::types::expr::Call;
use crate::java::types::index::TypeIndex;
use tree_sitter::Node;

const MESSAGE_BUILDER: &str = "com.google.protobuf.Message.Builder";
const MESSAGE_ENUM: &str = "com.google.protobuf.ProtocolMessageEnum";

pub fn upper_underscore(name: &str) -> String {
    let mut out = String::new();
    for (at, part) in name.chars().enumerate() {
        if at > 0 && part.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(part.to_ascii_uppercase());
    }
    out
}

pub fn avoid_value_setter(context: &Context, node: Node) {
    if node.tag() != "method_invocation" {
        return;
    }
    let Some(called) = node.child_by_field_name("name") else {
        return;
    };
    if !context.text(called).ends_with("Value") {
        return;
    }
    let Some(call) = context.resolver.resolve_call(node) else {
        return;
    };
    let index = context.resolver.index;
    if !index.is_subtype(&call.declaring, MESSAGE_BUILDER) || has_own_field(index, &call) {
        return;
    }
    let mut arguments = node.child_by_field_name("arguments").map_or_default(named_children);
    arguments.retain(|part| !part.kind().ends_with("comment"));
    let name = call.method.name.as_str();
    let at = match (name.get(..3), arguments.len()) {
        (Some("set" | "add"), 1) => 0,
        (Some("put"), 2) => 1,
        _ => return,
    };
    let argument = arguments[at];
    let Some(value) = integer_value(context, argument) else {
        return;
    };
    let setter = name.strip_suffix("Value").unwrap_or(name);
    let Some(enum_type) = enum_taken(index, &call.declaring, setter, (at, arguments.len())) else {
        return;
    };
    let mut fields = index.get(&enum_type).into_iter().flat_map(|info| &info.fields);
    let Some(constant) = fields.find(|field| field.name.ends_with("_VALUE") && field.number == Some(value)) else {
        return;
    };
    let mut imports = false;
    let qualified = qualify_class(context, node, &enum_type, &mut imports);
    let replacement = format!("{qualified}.{}", constant.name.trim_end_matches("_VALUE"));
    let mut fix = Fix::replace(called.start_byte(), called.end_byte(), setter).and(
        argument.start_byte(),
        argument.end_byte(),
        replacement,
    );
    if imports {
        fix = fix.with_imports();
    }
    let message = "Prefer using the enum-accepting rather than the int-accepting setter for enum fields.";
    context.report_fixed("AvoidValueSetter", node, position(node), message, &[fix]);
}

/// Whether the message has a field whose name itself ends in `value`, or the setter names no field.
fn has_own_field(index: &TypeIndex, call: &Call) -> bool {
    let Some(field_name) = call.method.name.get(3..).filter(|rest| !rest.is_empty()) else {
        return true;
    };
    let number = format!("{}_FIELD_NUMBER", upper_underscore(field_name));
    let misnamed = format!("{}_FIELD_NUMBER", field_name.to_ascii_uppercase());
    let outer = call.declaring.rsplit_once('.').and_then(|(outer, _)| index.get(outer));
    outer.is_some_and(|info| {
        let mut fields = info.fields.iter();
        fields.any(|field| field.name == number || field.name == misnamed)
    })
}

/// The enum that the last overload of a setter with one takes at `at`, among `count` parameters.
fn enum_taken(index: &TypeIndex, builder: &str, setter: &str, (at, count): (usize, usize)) -> Option<String> {
    let named = index
        .get(builder)?
        .methods
        .iter()
        .rev()
        .filter(|method| method.name == setter);
    named
        .filter(|method| method.parameters.len() == count)
        .map(|method| method.parameters[at].name())
        .find(|kind| index.is_subtype(kind, MESSAGE_ENUM))
}
