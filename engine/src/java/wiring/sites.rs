//! The places in instance methods that build or read the ambient form of a handed-in collaborator.
use super::handed::{Handed, Kind};
use super::{ID, time};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::scope::Resolver;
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

const CONFIGURING: &[&str] =
    &["configure", "register", "enable", "disable", "set", "with", "add", "activate", "deactivate", "findAndRegister", "copy"];

struct Site {
    kind: Kind,
    used: String,
}

pub fn report(file: &SourceFile, resolver: &Resolver, class: Node, handed: &[Handed], out: &mut Vec<Finding>) {
    let Some(body) = class.child_by_field_name("body") else { return };
    let clock = time::Derived::of(file, resolver, body);
    walk(body, |node| {
        if !matches!(node.kind(), "method_invocation" | "object_creation_expression") || !in_instance_method(node, body) {
            return;
        }
        let Some(site) = site(file, resolver, node) else { return };
        let Some(held) = handed.iter().find(|held| held.kind == site.kind) else { return };
        if falls_back(file, node, &held.field) || site.kind == Kind::Clock && clock.only_measures(file, node) {
            return;
        }
        out.push(Finding {
            file: file.path.clone(),
            line: file.line(node),
            column: file.column(node),
            rule: ID.to_string(),
            message: format!(
                "This class is given `{field}` but uses `{used}` here. Use `{field}`, so that what the caller passes in, \
                 a test's fake included, also applies to this call.",
                field = held.field,
                used = site.used,
            ),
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

/// The site sits in a choice that looks at the handed-in field: the default for when it is absent.
fn falls_back(file: &SourceFile, node: Node, field: &str) -> bool {
    let names = |part: Node| {
        let mut found = false;
        walk(part, |inner| found |= inner.kind() == "identifier" && file.text_of(inner) == field);
        found
    };
    let mut current = parent(node);
    while let Some(at) = current {
        let tested = match at.kind() {
            "ternary_expression" | "if_statement" => at.child_by_field_name("condition").is_some_and(names),
            "method_invocation" => at.child_by_field_name("name").is_some_and(|name| file.text_of(name).starts_with("requireNonNullElse")) && names(at),
            "method_declaration" => return false,
            _ => false,
        };
        if tested {
            return true;
        }
        current = parent(at);
    }
    false
}

fn arguments(call: Node) -> Vec<Node> {
    let list = call.child_by_field_name("arguments");
    list.map(|list| children(list).into_iter().filter(|part| part.is_named() && !part.kind().ends_with("comment")).collect()).unwrap_or_default()
}

fn site(file: &SourceFile, resolver: &Resolver, node: Node) -> Option<Site> {
    if node.kind() == "object_creation_expression" {
        return created(file, resolver, node);
    }
    let name = file.text_of(node.child_by_field_name("name")?);
    let count = arguments(node).len();
    let object = node.child_by_field_name("object")?;
    let receiver = resolver.receiver(unwrap(object))?;
    let found = |kind: Kind, used: &str| Some(Site { kind, used: used.to_string() });
    match receiver {
        Receiver::Static(class) => match (class.as_str(), name, count) {
            ("java.lang.System", "currentTimeMillis", 0) => found(Kind::Clock, "System.currentTimeMillis()"),
            ("java.lang.Math", "random", 0) => found(Kind::Random, "Math.random()"),
            ("java.util.concurrent.ThreadLocalRandom", "current", 0) => found(Kind::Random, "ThreadLocalRandom.current()"),
            (FUTURE, "supplyAsync" | "runAsync", 1) => found(Kind::Executor, "the common pool"),
            ("java.net.http.HttpClient", "newHttpClient", 0) => found(Kind::HttpClient, "HttpClient.newHttpClient()"),
            ("org.springframework.web.client.RestClient", "create", 0) => found(Kind::RestClient, "RestClient.create()"),
            ("org.springframework.web.reactive.function.client.WebClient", "create", 0) => found(Kind::WebClient, "WebClient.create()"),
            _ => None,
        },
        Receiver::Value(kind) => {
            let stage = matches!(kind.name().as_str(), FUTURE | STAGE);
            (stage && ASYNC_STAGES.contains(&(name, count))).then(|| Site { kind: Kind::Executor, used: format!("{name} without an executor") })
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
        "java.util.Random" | "java.security.SecureRandom" => Kind::Random,
        "okhttp3.OkHttpClient" => Kind::OkHttp,
        "org.springframework.web.client.RestTemplate" => Kind::RestTemplate,
        "com.fasterxml.jackson.databind.ObjectMapper" | "tools.jackson.databind.json.JsonMapper" if !configured(file, node) => Kind::Mapper,
        _ => return None,
    };
    Some(Site { kind, used: format!("new {}()", file.text_of(written)) })
}

/// A new mapper that is set up before it is used is a different mapper on purpose: a chain that starts with a
/// configuring call, or one kept in a variable or field that the code may go on to configure.
fn configured(file: &SourceFile, node: Node) -> bool {
    let Some(up) = parent(node) else { return false };
    let chained = up.kind() == "method_invocation" && up.child_by_field_name("object").is_some_and(|object| object.id() == node.id());
    if chained {
        let name = up.child_by_field_name("name").map(|name| file.text_of(name)).unwrap_or_default();
        return CONFIGURING.iter().any(|start| name.starts_with(start));
    }
    matches!(up.kind(), "variable_declarator" | "assignment_expression")
}
