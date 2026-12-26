//! StronglyTypeTime: an integral field that is only used to construct time types.
use super::Context;
use super::fix_helpers::qualify_type;
use super::fixes::Fix;
use super::lookup::field_of;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::model::Type;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

static UNIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)((_?IN)?_?(NANO|NANOSECOND|NSEC|_NS|MICRO|MSEC|USEC|MICROSECOND|MILLI|MILLISECOND|_MS|SEC|SECOND|MINUTE|MIN|HOUR|DAY)S?)?$").unwrap()
});

const FACTORIES: &[(&str, &[&str], Option<&str>)] = &[
    (
        "java.time.Duration",
        &["ofNanos", "ofMillis", "ofSeconds", "ofMinutes", "ofHours", "ofDays"],
        Some("long"),
    ),
    ("java.time.Instant", &["ofEpochMilli", "ofEpochSecond"], Some("long")),
    (
        "com.google.protobuf.util.Timestamps",
        &["fromNanos", "fromMicros", "fromMillis", "fromSeconds"],
        None,
    ),
    (
        "com.google.protobuf.util.Durations",
        &[
            "fromNanos",
            "fromMicros",
            "fromMillis",
            "fromSeconds",
            "fromMinutes",
            "fromHours",
            "fromDays",
        ],
        None,
    ),
    (
        "org.joda.time.Duration",
        &[
            "millis",
            "standardSeconds",
            "standardMinutes",
            "standardHours",
            "standardDays",
        ],
        Some("long"),
    ),
    (
        "org.joda.time.Instant",
        &["ofEpochMilli", "ofEpochSecond"],
        Some("long"),
    ),
];

fn rename(name: &str) -> String {
    let stripped = UNIT.replace_all(name, "").to_string();
    if stripped.is_empty() {
        name.to_string()
    } else {
        stripped
    }
}

/// The factory call that takes the field as its argument: the call, a key for the method, and the type it makes.
fn factory<'t>(context: &Context, usage: Node<'t>) -> Option<(Node<'t>, String, String)> {
    let list = parent(usage).filter(|holder| holder.kind() == "argument_list")?;
    let call = parent(list)?;
    match call.kind() {
        "method_invocation" => {
            let name = context.text(call.child_by_field_name("name")?);
            for (owner, names, parameter) in FACTORIES {
                if !names.contains(&name) {
                    continue;
                }
                let signature = format!("{owner}#{name}({})", parameter.map_or("_*", |kind| kind));
                if context.resolver.matches_sig(call, &signature) {
                    let (resolved, _) = context.resolver.call_formals(call)?;
                    let made = match &resolved.method.returns {
                        Type::Class(made, _) => made.clone(),
                        _ => return None,
                    };
                    return Some((call, format!("{owner}#{name}{:?}", resolved.method.parameters), made));
                }
            }
            None
        }
        "object_creation_expression" => {
            let (resolved, _) = context.resolver.call_formals(call)?;
            let class = resolved.declaring.clone();
            let known = matches!(class.as_str(), "org.joda.time.Instant" | "org.joda.time.DateTime");
            (known && resolved.method.parameters == [Type::Primitive("long")])
                .then(|| (call, format!("{class}#<init>"), class))
        }
        _ => None,
    }
}

/// What one check of `StronglyType` is built from: the types it replaces and the factory call that wraps a use.
pub(super) struct Strong {
    pub check: &'static str,
    /// The text of a replaceable field type (`int`, `byte[]`), `None` for any other type.
    pub replaces: fn(&Context, Node, Node) -> Option<String>,
    pub factory: for<'t> fn(&Context, Node<'t>) -> Option<(Node<'t>, String, String)>,
    pub rename: fn(&str) -> String,
}

pub fn strongly_type_time(context: &Context, root: Node) {
    let time = Strong {
        check: "StronglyTypeTime",
        replaces: time_primitive,
        factory,
        rename,
    };
    strongly_type(context, root, &time);
}

fn time_primitive(context: &Context, node: Node, declarator: Node) -> Option<String> {
    match context.resolver.declared_type(node, Some(declarator)) {
        Some(Type::Primitive(kind)) if matches!(kind, "int" | "long" | "float" | "double") => Some(kind.to_string()),
        Some(Type::Class(boxed, _)) => match boxed.as_str() {
            "java.lang.Integer" => Some("int".to_string()),
            "java.lang.Long" => Some("long".to_string()),
            "java.lang.Float" => Some("float".to_string()),
            "java.lang.Double" => Some("double".to_string()),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn strongly_type(context: &Context, root: Node, strong: &Strong) {
    let mut fields = Vec::new();
    walk(root, |node| {
        if node.tag() == "field_declaration" {
            fields.extend(replaceable_fields(context, node, strong));
        }
    });
    if fields.is_empty() {
        return;
    }
    walk(root, |node| {
        if matches!(node.kind(), "identifier" | "field_access") && super::values::value_name(node) {
            add_usage(context, node, strong, &mut fields);
        }
    });
    for field in &fields {
        let Some([first, rest @ ..]) = field.usages.as_deref() else {
            continue;
        };
        if rest.iter().all(|other| other.1 == first.1) {
            let list = field.usages.as_ref().expect("the usages");
            report(
                context,
                strong,
                field.declaration,
                field.declarator,
                &field.primitive,
                list,
            );
        }
    }
}

/// A constant that may be replaced by one of a time type.
struct Replaceable<'t> {
    declaration: Node<'t>,
    declarator: Node<'t>,
    name: &'t str,
    owner: String,
    primitive: String,
    /// The calls that turn it into the time type; none once it is used in another way.
    usages: Option<Vec<(Node<'t>, String, String)>>,
}

fn replaceable_fields<'t>(context: &'t Context, declaration: Node<'t>, strong: &Strong) -> Vec<Replaceable<'t>> {
    if !has_modifier(declaration, "final")
        || !super::members::hidden(declaration)
        || context.suppressed(strong.check, declaration)
    {
        return Vec::new();
    }
    let field = |declarator: Node<'t>| {
        let name = declarator.child_by_field_name("name")?;
        declarator.child_by_field_name("value")?;
        Some(Replaceable {
            declaration,
            declarator,
            name: context.text(name),
            primitive: (strong.replaces)(context, declaration, declarator)?,
            owner: crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, declaration)?,
            usages: Some(Vec::new()),
        })
    };
    declarators(declaration).into_iter().filter_map(field).collect()
}

fn add_usage<'t>(context: &Context, node: Node<'t>, strong: &Strong, fields: &mut [Replaceable<'t>]) {
    let name = if node.kind() == "identifier" {
        context.text(node)
    } else {
        let field = node.child_by_field_name("field");
        field.map_or_default(|part| context.text(part))
    };
    if !fields.iter().any(|field| field.name == name) {
        return;
    }
    let Some((declaring, _)) = field_of(context, node).filter(|(_, used)| used.name == name) else {
        return;
    };
    for field in fields.iter_mut() {
        if field.name != name || field.owner != declaring.name {
            continue;
        }
        match ((strong.factory)(context, node), field.usages.as_mut()) {
            (Some(found), Some(list)) => list.push(found),
            _ => field.usages = None,
        }
    }
}

fn report(
    context: &Context,
    strong: &Strong,
    declaration: Node,
    declarator: Node,
    primitive: &str,
    list: &[(Node, String, String)],
) {
    let (Some(name), Some(value)) = (
        declarator.child_by_field_name("name"),
        declarator.child_by_field_name("value"),
    ) else {
        return;
    };
    let (factory, _, made) = &list[0];
    let new_name = (strong.rename)(context.text(name));
    let type_name = qualify_type(context, declaration, made, &mut Fix::new());
    let select = if factory.kind() == "method_invocation" {
        let end = factory
            .child_by_field_name("name")
            .map_or(factory.end_byte(), |part| part.end_byte());
        context.file.text[factory.start_byte()..end].to_string()
    } else {
        let written = factory
            .child_by_field_name("type")
            .map_or_default(|part| context.text(part));
        format!("new {written}")
    };
    let modifiers = crate::java::helpers::modifiers(declaration).map_or_default(|part| context.text(part));
    let typed = if value.kind() == "array_initializer" {
        declaration
            .child_by_field_name("type")
            .map_or_default(|written| format!("new {} ", context.text(written)))
    } else {
        String::new()
    };
    let text = format!(
        "{modifiers} {type_name} {new_name} = {select}({typed}{});",
        context.text(value)
    );
    let mut next = declarator.next_sibling();
    while next.is_some_and(|part| part.kind().ends_with("comment")) {
        next = next.and_then(|part| part.next_sibling());
    }
    let end = next
        .filter(|part| part.kind() == ",")
        .map_or(declaration.end_byte(), |comma| comma.end_byte());
    let mut fix = Fix::replace(declaration.start_byte(), end, text);
    if type_name == made.rsplit('.').next().unwrap_or(made) {
        fix = fix.with_imports();
    }
    for (call, _, _) in list {
        fix = fix.and(call.start_byte(), call.end_byte(), new_name.clone());
    }
    let simple = made.rsplit(['.', '$']).next().unwrap_or(made);
    let message = format!(
        "This {primitive} is only used to construct {simple} instances. It would be clearer to strongly type the field instead."
    );
    context.report_fixed(strong.check, declaration, name.start_byte(), &message, &[fix]);
}
