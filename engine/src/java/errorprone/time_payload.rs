//! A default-zone `now()` that a test only stores: the whole argument of a Lombok builder setter or of a record
//! component, on a class that holds no logic, in a test that never reads the property back and names no zone, offset or
//! instant. Error Prone reports it; nitpicker does not, as the zone cannot change what such a test sees.
use super::Context;
use super::positions::arguments;
use super::testcode::{is_junit_test_code, is_testng_test_code};
use crate::engine::source::{parent, walk};
use crate::java::serial_fixtures::is_test_source;
use crate::java::types::model::ClassInfo;
use tree_sitter::Node;

const LOMBOK_DATA: &[&str] = &["lombok.Builder", "lombok.experimental.SuperBuilder", "lombok.Value", "lombok.Data"];
const LOMBOK_BUILDERS: &[&str] = &["lombok.Builder", "lombok.experimental.SuperBuilder"];
const PLAIN: &[&str] = &["<init>", "<clinit>", "equals", "hashCode", "toString", "canEqual", "builder", "toBuilder"];
const ZONED: &[&str] = &["ZoneId", "ZoneOffset", "UTC", "Instant", "atZone", "atOffset"];

/// The property `name` a field has, under the names its accessors can take.
fn accessors(name: &str) -> [String; 3] {
    let capital: String = name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect();
    [name.to_string(), format!("get{capital}"), format!("is{capital}")]
}

/// Whether the class declares nothing but state and what reads and writes it.
fn holds_data(info: &ClassInfo) -> bool {
    let record = info.record_components.is_some();
    let lombok = info.class_annotations.iter().any(|name| LOMBOK_DATA.contains(&name.as_str()));
    (record || lombok)
        && info.methods.iter().all(|method| {
            method.detail.generated
                || method.name.starts_with('$')
                || PLAIN.contains(&method.name.as_str())
                || info.fields.iter().any(|field| accessors(&field.name).contains(&method.name) || method.name == accessors(&field.name)[1].replacen("get", "set", 1))
        })
}

fn class<'c>(context: &'c Context, name: &str) -> Option<&'c ClassInfo> {
    context.resolver.index.get(name)
}

/// The class whose Lombok builder the chain of calls under `receiver` starts from.
fn built<'c>(context: &'c Context, receiver: Node) -> Option<&'c ClassInfo> {
    let mut at = receiver;
    loop {
        if at.kind() != "method_invocation" {
            return None;
        }
        let name = context.text(at.child_by_field_name("name")?);
        let object = at.child_by_field_name("object")?;
        if name == "builder" && arguments(at).is_empty() {
            let found = class(context, &context.resolver.class_name(object, context.text(object))?)?;
            return found.class_annotations.iter().any(|name| LOMBOK_BUILDERS.contains(&name.as_str())).then_some(found);
        }
        at = object;
    }
}

/// The class and the property the value is stored in, when storing it is all the surrounding expression does.
fn stored<'c>(context: &'c Context, value: Node) -> Option<(&'c ClassInfo, String)> {
    let list = parent(value).filter(|list| list.kind() == "argument_list")?;
    let call = parent(list)?;
    let values = arguments(call);
    match call.kind() {
        "method_invocation" if values.len() == 1 => {
            let property = context.text(call.child_by_field_name("name")?).to_string();
            let info = built(context, call.child_by_field_name("object")?)?;
            info.fields.iter().any(|field| field.name == property).then_some((info, property))
        }
        "object_creation_expression" => {
            let written = context.resolver.type_node(call.child_by_field_name("type")?)?;
            let info = class(context, &written.erased().name())?;
            let components = info.record_components.as_ref()?.len();
            let at = values.iter().position(|argument| argument.id() == value.id())?;
            let field = info.fields.iter().filter(|field| field.flags & crate::java::types::model::flag::STATIC == 0).nth(at)?;
            (components == values.len()).then(|| (info, field.name.clone()))
        }
        _ => None,
    }
}

/// Whether the file reads the property, by a call without arguments or a method reference.
fn read_back(context: &Context, property: &str) -> bool {
    let names = accessors(property);
    let mut found = false;
    walk(context.file.tree.root_node(), |node| {
        let read = match node.kind() {
            "method_invocation" if arguments(node).is_empty() => node.child_by_field_name("name"),
            "method_reference" => node.named_child(node.named_child_count().saturating_sub(1) as u32),
            _ => None,
        };
        found |= read.is_some_and(|name| names.iter().any(|wanted| wanted == context.text(name)));
    });
    found
}

/// Whether the method around the value names a zone, an offset or an instant, which a default-zone value may then meet.
fn zoned(context: &Context, value: Node) -> bool {
    let mut method = value;
    while let Some(holder) = parent(method) {
        method = holder;
        if holder.kind() == "method_declaration" {
            break;
        }
    }
    let mut found = false;
    walk(method, |node| {
        found |= matches!(node.kind(), "identifier" | "type_identifier") && ZONED.contains(&context.text(node));
    });
    found
}

fn in_test(context: &Context, node: Node) -> bool {
    context.test_only() || is_test_source(&context.file.path) || is_junit_test_code(context, node) || is_testng_test_code(context, node)
}

pub fn opaque(context: &Context, call: Node) -> bool {
    if !in_test(context, call) {
        return false;
    }
    stored(context, call).is_some_and(|(info, property)| holds_data(info) && !read_back(context, &property) && !zoned(context, call))
}
