//! `SelfBuiltClient` (#5056): a Spring service that builds its own outbound client and keeps it, so that no one can
//! give it another one. Spring's HTTP clients are left to the `SpringHttpClient*` and Boot builder rules. A class
//! that accepts the client in any constructor or method, that is a factory of it, or whose name ends in the client's
//! own (a wrapper such as `PluginHttpClient`) is left alone. So are a client built only under a condition, and a
//! field that Spring or Lombok can fill from outside. Building the project's own class around a client counts as
//! building the client (see `wrapper`).

mod consumer;
mod fields;
mod wrapper;

use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, has_modifier};
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

pub const ID: &str = "SelfBuiltClient";

const STEREOTYPES: &[&str] = &["Component", "Service", "Repository", "Controller", "RestController"];
const FACTORY_NAMES: &[&str] = &["Factory", "Builder", "Configuration", "Config"];
const CLIENTS: &[&str] = &[
    "okhttp3.OkHttpClient",
    "java.net.http.HttpClient",
    "org.apache.http.impl.client.CloseableHttpClient",
    "org.apache.hc.client5.http.impl.classic.CloseableHttpClient",
    "org.apache.kafka.clients.producer.KafkaProducer",
    "org.apache.kafka.clients.consumer.KafkaConsumer",
    "com.zaxxer.hikari.HikariDataSource",
    "redis.clients.jedis.JedisPool",
    "redis.clients.jedis.JedisPooled",
    "io.lettuce.core.RedisClient",
    "com.mongodb.client.MongoClient",
    "software.amazon.awssdk.services.s3.S3Client",
    "software.amazon.awssdk.services.sqs.SqsClient",
    "software.amazon.awssdk.services.sns.SnsClient",
    "software.amazon.awssdk.services.dynamodb.DynamoDbClient",
];

/// Other types through which a client, or its whole configuration, can be passed in.
const STAND_INS: &[(&str, &[&str])] = &[
    ("CloseableHttpClient", &["HttpClient"]),
    ("KafkaProducer", &["Producer", "ProducerFactory"]),
    ("KafkaConsumer", &["Consumer", "ConsumerFactory"]),
    ("HikariDataSource", &["DataSource", "HikariConfig"]),
    ("RedisClient", &["ClientResources"]),
];
const INJECTING: &[&str] = &["Autowired", "Inject", "Resource", "Value"];
const LOMBOK_SETTING: &[&str] = &["Setter", "Data", "AllArgsConstructor", "Builder"];

pub struct SelfBuiltClient;

fn simple(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn annotated(file: &SourceFile, node: Node, names: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|found| names.contains(&simple(found)))
}

/// Whether the expression is a new value made from nothing the object holds: a `new`, or a chain of calls that
/// starts at a class or at a `new`.
fn fresh(resolver: &Resolver, node: Node) -> bool {
    let mut at = unwrap(node);
    loop {
        match at.kind() {
            "object_creation_expression" => return !children(at).iter().any(|part| part.kind() == "class_body"),
            "method_invocation" => {
                let Some(object) = at.child_by_field_name("object") else {
                    return false;
                };
                if matches!(resolver.receiver(object), Some(Receiver::Static(_))) {
                    let name = at
                        .child_by_field_name("name")
                        .map(|name| resolver.file.text_of(name))
                        .unwrap_or_default();
                    return matches!(name, "builder" | "custom")
                        || name.starts_with("new")
                        || name.starts_with("create");
                }
                at = unwrap(object);
            }
            _ => return false,
        }
    }
}

/// The client type that `value` builds, unless it is made from a builder or client that was passed in.
fn built(file: &SourceFile, resolver: &Resolver, value: Node) -> Option<&'static str> {
    if !fresh(resolver, value) {
        return None;
    }
    let mut passed = false;
    walk(value, |node| {
        if node.kind() == "identifier" && parent(node).is_some_and(|list| list.kind() == "argument_list") {
            let kind = resolver.type_of(node).map(|kind| kind.name()).unwrap_or_default();
            passed |= kind.ends_with("Builder") || CLIENTS.contains(&kind.as_str());
        }
    });
    if passed || file.text_of(value).contains("->") {
        return None;
    }
    let name = resolver.type_of(value)?.name();
    CLIENTS.iter().find(|client| **client == name).copied()
}

/// Whether some constructor or method of the class takes a value of the type, however it is wrapped.
fn accepted(file: &SourceFile, body: Node, client: &str) -> bool {
    children(body)
        .iter()
        .filter(|member| matches!(member.kind(), "constructor_declaration" | "method_declaration"))
        .any(|member| takes_client(file, *member, client))
}

/// Whether the constructor or method takes a value of the type, however it is wrapped.
fn takes_client(file: &SourceFile, member: Node, client: &str) -> bool {
    member.child_by_field_name("parameters").is_some_and(|parameters| {
        children(parameters).iter().any(|parameter| {
            let spread = || {
                children(*parameter)
                    .into_iter()
                    .find(|part| part.is_named() && !matches!(part.kind(), "modifiers" | "variable_declarator"))
            };
            parameter
                .child_by_field_name("type")
                .or_else(|| (parameter.kind() == "spread_parameter").then(spread).flatten())
                .is_some_and(|kind| {
                    let stand_ins = STAND_INS
                        .iter()
                        .find(|(of, _)| *of == simple(client))
                        .map_or(&[][..], |(_, names)| names);
                    file.text_of(kind)
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| word == simple(client) || stand_ins.contains(&word))
                })
        })
    })
}

/// The instance fields that only the class itself fills.
fn own_fields<'f>(file: &'f SourceFile, body: Node) -> HashSet<&'f str> {
    children(body)
        .iter()
        .filter(|member| {
            member.kind() == "field_declaration"
                && !has_modifier(**member, "static")
                && !annotated(file, **member, INJECTING)
                && !annotated(file, **member, LOMBOK_SETTING)
        })
        .flat_map(|field| children(*field))
        .filter_map(|part| part.child_by_field_name("name"))
        .map(|name| file.text_of(name))
        .collect()
}

/// The values that set up instance fields: initializers, and assignments in constructors and `@PostConstruct`.
fn kept<'t>(file: &SourceFile, body: Node<'t>) -> Vec<Node<'t>> {
    let fields = own_fields(file, body);
    let mut values = Vec::new();
    for member in children(body) {
        match member.kind() {
            "field_declaration" => values.extend(
                children(member)
                    .iter()
                    .filter(|part| {
                        part.child_by_field_name("name")
                            .is_some_and(|name| fields.contains(file.text_of(name)))
                    })
                    .filter_map(|part| part.child_by_field_name("value")),
            ),
            "constructor_declaration" => assigned(file, &fields, member, &mut values),
            "method_declaration" if annotated(file, member, &["PostConstruct"]) => {
                assigned(file, &fields, member, &mut values)
            }
            _ => {}
        }
    }
    values
}

/// The right sides of unconditional assignments to the fields.
fn assigned<'t>(file: &SourceFile, fields: &HashSet<&str>, member: Node<'t>, values: &mut Vec<Node<'t>>) {
    walk(member, |node| {
        if node.kind() != "assignment_expression" || conditional(node, member) {
            return;
        }
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return;
        };
        let written = file.text_of(left);
        if fields.contains(written.strip_prefix("this.").unwrap_or(written)) && !shadowed(file, member, left) {
            values.push(right);
        }
    });
}

/// Whether the name written to is a local or a parameter of the member, not the field.
fn shadowed(file: &SourceFile, member: Node, left: Node) -> bool {
    if left.kind() != "identifier" {
        return false;
    }
    let mut found = false;
    walk(member, |node| {
        found |= matches!(node.kind(), "variable_declarator" | "formal_parameter")
            && node
                .child_by_field_name("name")
                .is_some_and(|name| file.text_of(name) == file.text_of(left));
    });
    found
}

fn conditional(node: Node, member: Node) -> bool {
    let mut current = parent(node);
    while let Some(at) = current.filter(|at| at.id() != member.id()) {
        if matches!(at.kind(), "if_statement" | "switch_expression" | "catch_clause") {
            return true;
        }
        current = parent(at);
    }
    false
}

/// A class that hands the client out is its provider.
fn provides(file: &SourceFile, body: Node, client: &str) -> bool {
    children(body).iter().any(|member| {
        member.kind() == "method_declaration"
            && !has_modifier(*member, "private")
            && member.child_by_field_name("type").is_some_and(|kind| {
                file.text_of(kind)
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == simple(client))
            })
    })
}

/// Whether the class carries a Spring stereotype, and not an annotation of the same name from another framework.
fn stereotyped(file: &SourceFile, resolver: &Resolver, class: Node) -> bool {
    annotation_names(file, class).iter().any(|written| {
        STEREOTYPES.contains(&simple(written))
            && resolver
                .class_name(class, written)
                .is_some_and(|name| name.starts_with("org.springframework."))
    })
}

fn managed(file: &SourceFile, resolver: &Resolver, class: Node) -> bool {
    let name = class
        .child_by_field_name("name")
        .map(|name| file.text_of(name))
        .unwrap_or_default();
    let factory_bean = ["interfaces", "superclass"]
        .iter()
        .filter_map(|part| class.child_by_field_name(part))
        .any(|part| file.text_of(part).contains("FactoryBean"));
    stereotyped(file, resolver, class)
        && !factory_bean
        && !annotated(file, class, LOMBOK_SETTING)
        && !FACTORY_NAMES.iter().any(|end| name.ends_with(end))
}

impl FileRule for SelfBuiltClient {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !super::in_main(project, &file.path) || !STEREOTYPES.iter().any(|name| file.text.contains(name)) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |class| {
            if class.kind() != "class_declaration" || !managed(file, &resolver, class) {
                return;
            }
            let Some(body) = class.child_by_field_name("body") else {
                return;
            };
            let class_name = class
                .child_by_field_name("name")
                .map(|name| file.text_of(name))
                .unwrap_or_default();
            for value in kept(file, body) {
                let found = match built(file, &resolver, value) {
                    Some(client) => Some((simple(client).to_string(), client))
                        .filter(|_| !accepted(file, body, client) && !provides(file, body, client)),
                    None => wrapper::of(project, &resolver, value)
                        .filter(|wrapper| !consumer::replaceable(project, file, &resolver, body, value, wrapper))
                        .filter(|_| !super::beans::reports(file, project, &resolver, value))
                        .map(|wrapper| (simple(&wrapper.class).to_string(), wrapper.client)),
                };
                let Some((shown, _)) = found.filter(|(_, client)| !class_name.ends_with(simple(client))) else {
                    continue;
                };
                out.push(Finding {
                    file: file.path.clone(),
                    line: file.line(value),
                    column: file.column(value),
                    rule: ID.to_string(),
                    message: format!(
                        "This class builds its own `{}`, so no test or configuration can give it another one. Take it \
                         as a constructor parameter.",
                        shown
                    ),
                    symbol: None,
                    priority: None,
                    arguments: None,
                    end: None,
                });
            }
        });
    }
}
