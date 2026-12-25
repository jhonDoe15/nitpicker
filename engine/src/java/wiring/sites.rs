//! The places in instance methods that build or read the ambient form of a handed-in collaborator.
use super::handed::{Handed, Kind};
use super::{ID, absent, time};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::java::helpers::arguments;
use crate::java::helpers::has_modifier;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::scope::Resolver;
use std::cell::OnceCell;
use tree_sitter::Node;

const FUTURE: &str = "java.util.concurrent.CompletableFuture";
const STAGE: &str = "java.util.concurrent.CompletionStage";
/// Stage methods that take the executor last, with the argument count of the form without one.
const ASYNC_STAGES: &[(&str, usize)] = &[
    ("thenApplyAsync", 1),
    ("thenAcceptAsync", 1),
    ("thenRunAsync", 1),
    ("thenComposeAsync", 1),
    ("whenCompleteAsync", 1),
    ("handleAsync", 1),
    ("exceptionallyAsync", 1),
    ("thenCombineAsync", 2),
    ("thenAcceptBothAsync", 2),
    ("applyToEitherAsync", 2),
];

const CONFIGURING: &[&str] = &[
    "configure",
    "register",
    "enable",
    "disable",
    "set",
    "with",
    "add",
    "activate",
    "deactivate",
    "findAndRegister",
    "copy",
    "newBuilder",
];
/// Accessors through which a new client or mapper is set up.
const SETTINGS: &[&str] = &["getFactory", "getMessageConverters", "getInterceptors"];
/// The names of a mapper that stands for the JSON mapper of the application, not for one format or purpose.
const PLAIN_MAPPERS: &[&str] = &["mapper", "objectmapper", "jsonmapper", "json", "om"];
const FACTORY_PREFIXES: &[&str] = &["new", "create", "build"];

struct Site {
    kind: Kind,
    used: String,
}

pub fn report(file: &SourceFile, resolver: &Resolver, class: Node, handed: &[Handed], out: &mut Vec<Finding>) {
    let Some(body) = class.child_by_field_name("body") else {
        return;
    };
    let measures = OnceCell::new();
    let absent = OnceCell::new();
    walk(body, |node| {
        if !matches!(node.kind(), "method_invocation" | "object_creation_expression") || !in_instance_method(node, body)
        {
            return;
        }
        let Some(site) = site(file, resolver, node) else { return };
        let plain = |held: &&Handed| {
            held.kind != Kind::Mapper || PLAIN_MAPPERS.contains(&held.field.to_ascii_lowercase().as_str())
        };
        let Some(held) = handed.iter().filter(|held| held.kind == site.kind).find(plain) else {
            return;
        };
        if absent
            .get_or_init(|| absent::tested(file, body))
            .contains(held.field.as_str())
            || made_by_factory(file, node)
            || site.kind == Kind::Clock && *measures.get_or_init(|| time::measures(file, resolver, body))
        {
            return;
        }
        let given = if held.inherited {
            format!(
                "passes `{}` to its superclass but uses `{}` here. Use what it passes on",
                held.field, site.used
            )
        } else {
            format!(
                "is given `{field}` but uses `{used}` here. Use `{field}`",
                field = held.field,
                used = site.used
            )
        };
        out.push(Finding {
            file: file.path.clone(),
            line: file.line(node),
            column: file.column(node),
            rule: ID.to_string(),
            message: format!("This class {given}, so that what the caller passes in, a test's fake included, also applies to this call."),
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        });
    });
}

/// Inside a method of this class that is not static, and not inside a type declared in it.
fn in_instance_method(node: Node, body: Node) -> bool {
    let mut current = parent(node);
    let mut method = None;
    while let Some(at) = current {
        if at.id() == body.id() {
            return method.is_some_and(|method| !has_modifier(method, "static"));
        }
        match at.kind() {
            "method_declaration" => method = Some(at),
            "class_body" | "enum_body" | "record_declaration" | "interface_body" => return false,
            _ => {}
        }
        current = parent(at);
    }
    false
}

/// What a `newX`, `createX` or `buildX` method returns is a new one on purpose.
fn made_by_factory(file: &SourceFile, node: Node) -> bool {
    let mut at = node;
    while let Some(up) = parent(at).filter(|up| {
        up.kind() == "method_invocation"
            && up
                .child_by_field_name("object")
                .is_some_and(|object| object.id() == at.id())
    }) {
        at = up;
    }
    let Some(statement) = parent(at).filter(|up| up.kind() == "return_statement") else {
        return false;
    };
    let mut current = parent(statement);
    while let Some(up) = current {
        if up.kind() == "method_declaration" {
            let name = up
                .child_by_field_name("name")
                .map(|name| file.text_of(name))
                .unwrap_or_default();
            return FACTORY_PREFIXES.iter().any(|prefix| name.starts_with(prefix));
        }
        current = parent(up);
    }
    false
}

fn site(file: &SourceFile, resolver: &Resolver, node: Node) -> Option<Site> {
    if node.kind() == "object_creation_expression" {
        return created(file, resolver, node);
    }
    let name = file.text_of(node.child_by_field_name("name")?);
    let count = arguments(node).len();
    let object = node.child_by_field_name("object")?;
    let receiver = resolver.receiver(unwrap(object))?;
    let found = |kind: Kind, used: &str| {
        Some(Site {
            kind,
            used: used.to_string(),
        })
    };
    match receiver {
        Receiver::Static(class) => match (class.as_str(), name, count) {
            ("java.lang.System", "currentTimeMillis", 0) => found(Kind::Clock, "System.currentTimeMillis()"),
            ("java.lang.Math", "random", 0) => found(Kind::Random, "Math.random()"),
            ("java.util.concurrent.ThreadLocalRandom", "current", 0) => {
                found(Kind::Random, "ThreadLocalRandom.current()")
            }
            (FUTURE, "supplyAsync" | "runAsync", 1) => found(Kind::Executor, "the common pool"),
            ("java.net.http.HttpClient", "newHttpClient", 0) => found(Kind::HttpClient, "HttpClient.newHttpClient()"),
            ("org.springframework.web.client.RestClient", "create", 0) => {
                found(Kind::RestClient, "RestClient.create()")
            }
            ("org.springframework.web.reactive.function.client.WebClient", "create", 0) => {
                found(Kind::WebClient, "WebClient.create()")
            }
            _ => None,
        },
        Receiver::Value(kind) => {
            let stage = matches!(kind.name().as_str(), FUTURE | STAGE);
            (stage && ASYNC_STAGES.contains(&(name, count))).then(|| Site {
                kind: Kind::Executor,
                used: format!("{name} without an executor"),
            })
        }
    }
}

fn created(file: &SourceFile, resolver: &Resolver, node: Node) -> Option<Site> {
    if !arguments(node).is_empty() || children(node).iter().any(|part| part.kind() == "class_body") {
        return None;
    }
    let written = node.child_by_field_name("type")?;
    let class = resolver.class_name(node, file.text_of(written))?;
    let kind = match class.as_str() {
        "java.util.Date" => Kind::Clock,
        "java.util.Random" => Kind::Random,
        "java.security.SecureRandom" => Kind::SecureRandom,
        "okhttp3.OkHttpClient" if used_as_built(file, node) => Kind::OkHttp,
        "org.springframework.web.client.RestTemplate" if used_as_built(file, node) => Kind::RestTemplate,
        "com.fasterxml.jackson.databind.ObjectMapper"
        | "com.fasterxml.jackson.databind.json.JsonMapper"
        | "tools.jackson.databind.json.JsonMapper"
            if used_as_built(file, node) =>
        {
            Kind::Mapper
        }
        _ => return None,
    };
    Some(Site {
        kind,
        used: format!("new {}()", file.text_of(written)),
    })
}

/// A new client or mapper that is called on the spot. One that is kept, returned or handed on, or whose first call
/// sets it up, may be configured on purpose.
fn used_as_built(file: &SourceFile, node: Node) -> bool {
    let Some(up) = parent(node) else { return false };
    if up.kind() != "method_invocation"
        || up
            .child_by_field_name("object")
            .is_none_or(|object| object.id() != node.id())
    {
        return false;
    }
    let name = up
        .child_by_field_name("name")
        .map(|name| file.text_of(name))
        .unwrap_or_default();
    !SETTINGS.contains(&name) && !CONFIGURING.iter().any(|start| name.starts_with(start))
}
