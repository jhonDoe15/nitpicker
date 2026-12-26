//! Checks on protocol buffer builders: ProtoTruthMixedDescriptors, SetUnrecognized, RedundantSetterCall.
use super::Context;
use super::consts::{Const, constant};
use super::fixes::Fix;
use super::lookup::field_of;
use super::owners::{is_descendant, receiver_name};
use super::parts::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::java::errorprone::owners::is_annotated_class;
use crate::java::errorprone::parts::name_text;
use crate::java::types::model::Type;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::OnceLock;
use tree_sitter::Node;

/// The class that owns what an expression names: a field, or the method a call resolves to.
fn owner_class(context: &Context, expression: Node) -> Option<String> {
    match expression.kind() {
        "method_invocation" => context
            .resolver
            .resolve_call(expression)
            .map(|resolved| resolved.declaring),
        _ => field_of(context, expression).map(|(declaring, _)| declaring.name.clone()),
    }
}

fn instance_below(context: &Context, call: Node, classes: &[&str], names: &[&str]) -> bool {
    call.kind() == "method_invocation"
        && names.contains(&name_text(context, call))
        && receiver_name(context, call, false).is_some_and(|owner| is_descendant(context, &owner, classes))
}

fn is_assert_that(context: &Context, call: Node) -> bool {
    call.kind() == "method_invocation"
        && name_text(context, call) == "assertThat"
        && receiver_name(context, call, true)
            .is_some_and(|owner| owner == "com.google.common.truth.extensions.proto.ProtoTruth")
}

fn is_ignoring(context: &Context, call: Node) -> bool {
    instance_below(
        context,
        call,
        &[
            "com.google.common.truth.extensions.proto.ProtoFluentAssertion",
            "com.google.common.truth.extensions.proto.ProtoSubject",
        ],
        &["ignoringFields"],
    )
}

pub fn proto_truth_mixed_descriptors(context: &Context, node: Node) {
    if node.tag() != "method_invocation" || name_text(context, node) != "ignoringFields" || !is_ignoring(context, node)
    {
        return;
    }
    let index = context.resolver.index;
    let types: BTreeSet<String> = arguments(node)
        .into_iter()
        .filter_map(|argument| owner_class(context, argument))
        .filter(|owner| index.is_subtype(owner, "com.google.protobuf.Message"))
        .collect();
    let message = "The arguments passed to `ignoringFields` are inconsistent with the proto which is the subject of the assertion.";
    if types.len() > 1 {
        context.report_fixed("ProtoTruthMixedDescriptors", node, preferred(node), message, &[]);
        return;
    }
    let Some(proto) = types.into_iter().next() else { return };
    let mut current = node.child_by_field_name("object");
    while let Some(receiver) = current {
        if is_assert_that(context, receiver) {
            if mismatched(context, receiver, &proto) {
                context.report_fixed("ProtoTruthMixedDescriptors", node, preferred(node), message, &[]);
            }
            return;
        }
        current = match receiver.kind() {
            "method_invocation" | "field_access" => receiver.child_by_field_name("object"),
            "method_reference" => receiver.named_child(0),
            _ => None,
        };
    }
}

fn mismatched(context: &Context, assertion: Node, proto: &str) -> bool {
    let args = arguments(assertion);
    let [argument] = args.as_slice() else { return false };
    let Some(mut subject) = context.resolver.type_of(*argument) else {
        return false;
    };
    let index = context.resolver.index;
    if matches!(&subject, Type::Class(name, _) if index.is_subtype(name, "java.lang.Iterable")) {
        let Some(given) = index.arguments_as(&subject, "java.lang.Iterable") else {
            return false;
        };
        match given.as_slice() {
            [] => return false,
            [only] => subject = only.clone(),
            _ => return false,
        }
    }
    matches!(&subject, Type::Class(name, _) if name != proto && index.is_subtype(name, "com.google.protobuf.GeneratedMessage"))
}

pub fn set_unrecognized(context: &Context, node: Node) {
    if node.tag() != "method_invocation" {
        return;
    }
    let name = name_text(context, node);
    if !(name.starts_with("add") || name.starts_with("set"))
        || !instance_below(context, node, &["com.google.protobuf.MessageLite.Builder"], &[name])
    {
        return;
    }
    let args = arguments(node);
    let [argument] = args.as_slice() else { return };
    let Some((owner, field)) = field_of(context, *argument) else {
        return;
    };
    let index = context.resolver.index;
    if field.name != "UNRECOGNIZED" || !index.is_subtype(&owner.name, "com.google.protobuf.Internal.EnumLite") {
        return;
    }
    let has_value = owner.fields.iter().any(|member| member.name == "UNRECOGNIZED_VALUE")
        || owner.methods.iter().any(|member| member.name == "UNRECOGNIZED_VALUE");
    if !has_value {
        let message =
            "Setting a proto field to an UNRECOGNIZED value will result in an exception at runtime when building.";
        context.report_fixed("SetUnrecognized", node, preferred(node), message, &[]);
    }
}

const BUILDERS: [&str; 2] = [
    "com.google.protobuf.GeneratedMessage.Builder",
    "com.google.protobuf.GeneratedMessageLite.Builder",
];

fn setter_name() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"^(set|add|clear|put).+$").unwrap())
}

fn in_auto_value_builder(context: &Context, class: &str) -> bool {
    is_annotated_class(context, class, "com.google.auto.value.AutoValue.Builder")
}

/// A setter of a protocol buffer builder, or an abstract method of an `@AutoValue.Builder` that returns the builder.
fn fluent_setter(context: &Context, call: Node) -> bool {
    if call.kind() != "method_invocation" {
        return false;
    }
    if instance_below(context, call, &BUILDERS, &[name_text(context, call)])
        && setter_name().is_match(name_text(context, call))
    {
        return true;
    }
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    resolved.method.is_abstract
        && in_auto_value_builder(context, &resolved.declaring)
        && resolved.method.returns.erased().name() == resolved.declaring
}

fn terminal(context: &Context, call: Node) -> bool {
    if !fluent_setter(context, call) {
        return false;
    }
    let Some(up) = crate::engine::source::parent(call) else {
        return true;
    };
    !(up.kind() == "method_invocation"
        && up
            .child_by_field_name("object")
            .is_some_and(|object| object.id() == call.id())
        && fluent_setter(context, up))
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone)]
enum Field {
    Single(String),
    Repeated(String, i32),
    Map(String, String, String),
    OneOf(String),
}

struct Setter<'t> {
    call: Node<'t>,
    name: String,
    argument: Node<'t>,
}

/// What tells two constant keys apart, and how the key prints.
fn key_text(value: &Const) -> Option<(String, String)> {
    Some(match value {
        Const::Int(number) => ("int".into(), number.to_string()),
        Const::Long(number) => ("long".into(), number.to_string()),
        Const::Bool(flag) => ("boolean".into(), flag.to_string()),
        Const::Str(text) => ("String".into(), text.clone()),
        Const::Char(unit) => ("char".into(), char::from_u32(u32::from(*unit))?.to_string()),
        Const::Float(_) | Const::Double(_) => return None,
    })
}

fn proto_fields(context: &Context, owner: &str) -> BTreeSet<String> {
    let Some(info) = context.resolver.index.get(owner) else {
        return BTreeSet::new();
    };
    info.fields
        .iter()
        .filter_map(|field| field.name.strip_suffix("_FIELD_NUMBER"))
        .map(|name| name.replace('_', "").to_ascii_uppercase())
        .collect()
}

fn upper_camel(constant: &str) -> String {
    constant
        .split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map_or_default(|first| first.to_ascii_uppercase().to_string() + &letters.as_str().to_ascii_lowercase())
        })
        .collect()
}

fn one_of_setters(context: &Context, owner: &str) -> Vec<(String, String)> {
    let index = context.resolver.index;
    let mut found = Vec::new();
    for nested in index.nested(owner) {
        if !index.is_subtype(&nested, "com.google.protobuf.AbstractMessageLite.InternalOneOfEnum") {
            continue;
        }
        let simple = nested.rsplit('.').next().unwrap_or_default();
        let one_of = simple.strip_suffix("Case").unwrap_or(simple).to_string();
        let Some(info) = index.get(&nested) else { continue };
        for field in info
            .fields
            .iter()
            .filter(|field| field.flags & crate::java::types::model::flag::ENUM != 0 && field.name != "ONEOF_NOT_SET")
        {
            found.push((format!("set{}", upper_camel(&field.name)), one_of.clone()));
        }
    }
    found
}

fn times(count: usize) -> String {
    if count == 2 {
        "twice".to_string()
    } else {
        format!("{count} times")
    }
}

pub fn redundant_setter_call(context: &Context, node: Node) {
    if node.tag() != "method_invocation" || !terminal(context, node) {
        return;
    }
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return;
    };
    let Some(setters) = setters(context, node, &resolved.method.returns.erased().name()) else {
        return;
    };
    let mut fields: Vec<&Field> = setters.iter().map(|(field, _)| field).collect();
    fields.sort();
    fields.dedup();
    for field in fields {
        let own = setters.iter().filter(|(each, _)| each == field);
        let locations: Vec<&Setter> = own.map(|(_, setter)| setter).collect();
        if locations.len() > 1 {
            describe(context, node, field, &locations);
        }
    }
}

/// The setters of a chain that returns the builder `returned`, from the last call back; none when a map key cannot be
/// told apart from others.
fn setters<'t>(context: &Context, last: Node<'t>, returned: &str) -> Option<Vec<(Field, Setter<'t>)>> {
    let message = Message::of(context, returned);
    let mut setters = Vec::new();
    let mut current = Some(last);
    while let Some(call) = current.filter(|call| fluent_setter(context, *call)) {
        let Some(each) = context.resolver.resolve_call(call) else {
            break;
        };
        let name = &each.method.name;
        if each.method.returns.erased().name() != returned || name.ends_with("Builder") {
            break;
        }
        let field_name = message
            .as_ref()
            .map_or(name.as_str(), |message| message.field_name(name));
        let is_auto = in_auto_value_builder(context, &each.declaring);
        if let Some((field, argument)) = set_field(context, &arguments(call), field_name, is_auto)? {
            let one_ofs = message.iter().flat_map(|message| &message.one_ofs);
            let one_of = one_ofs.filter(|(setter, _)| setter == field_name).take(1);
            let one_of = one_of.map(|(_, one_of)| Field::OneOf(one_of.clone()));
            for field in std::iter::once(field).chain(one_of) {
                let setter = Setter {
                    call,
                    name: name.clone(),
                    argument,
                };
                setters.push((field, setter));
            }
        }
        current = call.child_by_field_name("object");
    }
    Some(setters)
}

/// The field a call with these arguments sets, and the argument it gives it: `Some(None)` for a call that sets no
/// known field, `None` when the key of a map entry cannot be compared.
fn set_field<'t>(context: &Context, args: &[Node<'t>], name: &str, is_auto: bool) -> Option<Option<(Field, Node<'t>)>> {
    let is_set = name.starts_with("set");
    Some(match args {
        [value] if is_set || is_auto => Some((Field::Single(name.to_string()), *value)),
        [position, value] if is_set => match constant(context, *position) {
            Some(Const::Int(position)) => Some((Field::Repeated(name.to_string(), position), *value)),
            _ => None,
        },
        [key, value] if name.starts_with("put") => match constant(context, *key) {
            Some(key) => {
                let (kind, text) = key_text(&key)?;
                Some((Field::Map(name.to_string(), kind, text), *value))
            }
            None => None,
        },
        _ => None,
    })
}

/// A protocol buffer message whose builder is used.
struct Message {
    /// Each setter of a `oneof` with the name of the `oneof`.
    one_ofs: Vec<(String, String)>,
    fields: BTreeSet<String>,
}

impl Message {
    fn of(context: &Context, builder: &str) -> Option<Self> {
        let index = context.resolver.index;
        let (owner, _) = builder.rsplit_once('.')?;
        let is_message = index.has(owner) && index.is_subtype(owner, "com.google.protobuf.MessageLite");
        is_message.then(|| Self {
            one_ofs: one_of_setters(context, owner),
            fields: proto_fields(context, owner),
        })
    }

    /// The setter without `Value` and `Bytes`, which set the same field in another form.
    fn field_name<'n>(&self, setter: &'n str) -> &'n str {
        let is_other_form = setter
            .strip_prefix("set")
            .is_some_and(|field| !self.fields.contains(&field.to_ascii_uppercase()));
        if !is_other_form {
            return setter;
        }
        let name = setter.strip_suffix("Value").unwrap_or(setter);
        name.strip_suffix("Bytes").unwrap_or(name)
    }
}

fn describe(context: &Context, node: Node, field: &Field, locations: &[&Setter]) {
    let removable = !matches!(field, Field::OneOf(_));
    let sources: BTreeSet<&str> = locations.iter().map(|setter| context.text(setter.argument)).collect();
    let mut fix = Fix::new();
    if removable && sources.len() == 1 {
        for setter in &locations[1..] {
            if let Some(object) = setter.call.child_by_field_name("object") {
                fix = fix.and(object.end_byte(), setter.call.end_byte(), "");
            }
        }
    }
    let shown = match field {
        Field::Single(name) => format!("{name}(..)"),
        Field::Repeated(name, position) => format!("{name}({position}, ..)"),
        Field::Map(name, _, key) => format!("{name}({key}, ..)"),
        Field::OneOf(name) => {
            let names: BTreeSet<&str> = locations.iter().map(|setter| setter.name.as_str()).collect();
            format!(
                "The oneof `{name}` (set via {})",
                names.into_iter().collect::<Vec<_>>().join(", ")
            )
        }
    };
    let same = if !removable {
        ""
    } else if sources.len() == 1 {
        " with the same argument"
    } else {
        " with different arguments"
    };
    let message = format!(
        "{shown} was called {}{same}. Setting the same field multiple times is redundant, and could mask a bug.",
        times(locations.len())
    );
    let first = locations[0].argument;
    context.report_fixed("RedundantSetterCall", node, preferred(first), &message, &[fix]);
}
