//! A default-zone `ZonedDateTime` or `OffsetDateTime` that a test only stores: the whole argument of a Lombok builder
//! setter or of a record component, on a class that holds no logic of its own, in a test that never reads the property
//! back and names no zone, offset or instant. Error Prone reports it; nitpicker does not. Only these two types keep the
//! instant, so comparing them gives the same answer in every zone. A `LocalDate` or `LocalDateTime` loses the zone, so
//! it is skipped only when the object holding it also never leaves the method.
use super::Context;
use super::positions::arguments;
use super::testcode::{is_junit_test_code, is_testng_test_code};
use crate::engine::source::{parent, walk};
use crate::java::serial_fixtures::is_test_source;
use crate::java::types::model::ClassInfo;
use tree_sitter::Node;

const LOSES_ZONE: &[&str] = &["java.time.LocalDate", "java.time.LocalDateTime"];
const KEEPS_INSTANT: &[&str] = &["java.time.ZonedDateTime", "java.time.OffsetDateTime"];
const LOMBOK_BUILDERS: &[&str] = &["lombok.Builder", "lombok.experimental.SuperBuilder"];
const PLAIN: &[&str] = &[
    "<init>",
    "<clinit>",
    "equals",
    "hashCode",
    "toString",
    "canEqual",
    "builder",
    "toBuilder",
];
const ZONED: &[&str] = &["ZoneId", "ZoneOffset", "UTC", "Instant", "Clock", "atZone", "atOffset"];

/// The property `name` a field has, under the names its accessors can take.
fn accessors(name: &str) -> [String; 3] {
    let capital: String = name
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .chain(name.chars().skip(1))
        .collect();
    [name.to_string(), format!("get{capital}"), format!("is{capital}")]
}

/// The names of the class's state. A class file read from the class path keeps no private field, so the setters of the
/// nested builder name them.
fn properties(context: &Context, info: &ClassInfo) -> Vec<String> {
    let builder = info
        .methods
        .iter()
        .find(|method| method.name == "builder" && method.is_static)
        .and_then(|method| class(context, &method.returns.erased().name()));
    let set = builder
        .into_iter()
        .flat_map(|builder| &builder.methods)
        .filter(|method| method.parameters.len() == 1 && method.name != "<init>");
    info.fields
        .iter()
        .map(|field| field.name.clone())
        .chain(set.map(|method| method.name.clone()))
        .collect()
}

/// Whether the class declares nothing but state and what reads and writes it.
fn holds_data(context: &Context, info: &ClassInfo) -> bool {
    let properties = properties(context, info);
    (info.record_components.is_some() || lombok_built(info))
        && info.methods.iter().all(|method| {
            method.detail.generated
                || method.name.starts_with('$')
                || PLAIN.contains(&method.name.as_str())
                || properties.iter().any(|property| {
                    accessors(property).contains(&method.name)
                        || method.name == accessors(property)[1].replacen("get", "set", 1)
                })
        })
}

/// Whether Lombok writes the class a builder: the source says so, and a class file, which keeps no `@Builder`, has
/// the static `builder()` that returns the nested builder.
fn lombok_built(info: &ClassInfo) -> bool {
    info.class_annotations
        .iter()
        .any(|name| LOMBOK_BUILDERS.contains(&name.as_str()))
        || info.methods.iter().any(|method| {
            let returned = method.returns.erased().name();
            method.name == "builder"
                && method.is_static
                && method.parameters.is_empty()
                && returned.starts_with(&format!("{}.", info.name))
                && returned.ends_with("Builder")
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
            return lombok_built(found).then_some(found);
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
            properties(context, info)
                .contains(&property)
                .then_some((info, property))
        }
        "object_creation_expression" => {
            let written = context.resolver.type_node(call.child_by_field_name("type")?)?;
            let info = class(context, &written.erased().name())?;
            let components = info.record_components.as_ref()?.len();
            let at = values.iter().position(|argument| argument.id() == value.id())?;
            let field = info
                .fields
                .iter()
                .filter(|field| field.flags & crate::java::types::model::flag::STATIC == 0)
                .nth(at)?;
            (components == values.len()).then(|| (info, field.name.clone()))
        }
        _ => None,
    }
}

/// Whether the file reads the property, by a call without arguments, a field access or a method reference.
fn read_back(context: &Context, property: &str) -> bool {
    accessors(property).iter().any(|wanted| {
        context.scopes().uses(wanted).iter().any(|used| {
            if used.kind() == "field_access" {
                return true;
            }
            parent(*used).is_some_and(|holder| match holder.kind() {
                "method_invocation" => {
                    holder.child_by_field_name("name") == Some(*used) && arguments(holder).is_empty()
                }
                "method_reference" => {
                    holder.named_child(holder.named_child_count().saturating_sub(1) as u32) == Some(*used)
                }
                _ => false,
            })
        })
    })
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
    context.test_only()
        || is_test_source(&context.file.path)
        || is_junit_test_code(context, node)
        || is_testng_test_code(context, node)
}

/// Whether the object the value is stored in never leaves the method: it is the start of a local whose every other
/// mention reads another property of it, so no code under test can see the value.
fn confined(context: &Context, value: Node, info: &ClassInfo, property: &str) -> bool {
    let Some(mut built) = parent(value).and_then(parent) else {
        return false;
    };
    while let Some(outer) = parent(built)
        .filter(|outer| outer.kind() == "method_invocation" && outer.child_by_field_name("object") == Some(built))
    {
        built = outer;
    }
    if built.kind() == "method_invocation"
        && built
            .child_by_field_name("name")
            .is_none_or(|name| context.text(name) != "build")
    {
        return false;
    }
    let Some(declarator) = parent(built).filter(|holder| holder.kind() == "variable_declarator") else {
        return false;
    };
    let Some(holder) = parent(declarator)
        .filter(|declaration| declaration.kind() == "local_variable_declaration")
        .and_then(parent)
    else {
        return false;
    };
    let scope = parent(holder)
        .filter(|_| holder.kind() == "switch_block_statement_group")
        .unwrap_or(holder);
    let Some(declared) = declarator.child_by_field_name("name") else {
        return false;
    };
    let others: Vec<String> = properties(context, info)
        .into_iter()
        .filter(|other| other != property)
        .flat_map(|other| accessors(&other))
        .collect();
    let mut kept = true;
    walk(scope, |node| {
        if node.kind() != "identifier" || node.id() == declared.id() || context.text(node) != context.text(declared) {
            return;
        }
        kept &= parent(node).is_some_and(|call| {
            call.kind() == "method_invocation"
                && call.child_by_field_name("object") == Some(node)
                && arguments(call).is_empty()
                && call
                    .child_by_field_name("name")
                    .is_some_and(|name| others.iter().any(|other| other == context.text(name)))
        });
    });
    kept
}

pub fn opaque(context: &Context, call: Node, owner: &str) -> bool {
    let keeps_instant = KEEPS_INSTANT.contains(&owner);
    if !(keeps_instant || LOSES_ZONE.contains(&owner)) || !in_test(context, call) {
        return false;
    }
    stored(context, call).is_some_and(|(info, property)| {
        holds_data(context, info)
            && !read_back(context, &property)
            && !zoned(context, call)
            && (keeps_instant || confined(context, call, info, &property))
    })
}
