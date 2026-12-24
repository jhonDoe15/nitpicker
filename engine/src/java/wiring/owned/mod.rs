//! `SelfBuiltClient` (#5056): a Spring service that builds its own outbound client and keeps it, so that no one can
//! give it another one. Spring's HTTP clients are left to the `SpringHttpClient*` and Boot builder rules. A class
//! that accepts the client in any constructor or method, that is a factory of it, or whose name ends in the client's
//! own (a wrapper such as `PluginHttpClient`) is left alone.

use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, has_modifier};
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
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

pub struct SelfBuiltClient;

fn simple(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn annotated(file: &SourceFile, node: Node, names: &[&str]) -> bool {
    annotation_names(file, node).iter().any(|found| names.contains(&simple(found)))
}

/// Whether the expression is a new value made from nothing the object holds: a `new`, or a chain of calls that
/// starts at a class or at a `new`.
fn fresh(resolver: &Resolver, node: Node) -> bool {
    let mut at = unwrap(node);
    loop {
        match at.kind() {
            "object_creation_expression" => return !children(at).iter().any(|part| part.kind() == "class_body"),
            "method_invocation" => {
                let Some(object) = at.child_by_field_name("object") else { return false };
                if matches!(resolver.receiver(object), Some(Receiver::Static(_))) {
                    return true;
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
    children(body).iter().filter(|member| matches!(member.kind(), "constructor_declaration" | "method_declaration")).any(|member| {
        member.child_by_field_name("parameters").is_some_and(|parameters| {
            children(parameters).iter().any(|parameter| {
                parameter.child_by_field_name("type").is_some_and(|kind| {
                    file.text_of(kind).split(|c: char| !c.is_alphanumeric()).any(|word| word == simple(client))
                })
            })
        })
    })
}

/// The values that set up instance fields: initializers, and assignments in constructors and `@PostConstruct`.
fn kept<'t>(file: &SourceFile, body: Node<'t>) -> Vec<Node<'t>> {
    let mut values = Vec::new();
    for member in children(body) {
        match member.kind() {
            "field_declaration" if !has_modifier(member, "static") => {
                values.extend(children(member).iter().filter_map(|part| part.child_by_field_name("value")));
            }
            "constructor_declaration" => assigned(file, body, member, &mut values),
            "method_declaration" if annotated(file, member, &["PostConstruct"]) => assigned(file, body, member, &mut values),
            _ => {}
        }
    }
    values
}

/// The right sides of assignments to a field of the class.
fn assigned<'t>(file: &SourceFile, body: Node<'t>, member: Node<'t>, values: &mut Vec<Node<'t>>) {
    let fields: Vec<&str> = children(body)
        .iter()
        .filter(|member| member.kind() == "field_declaration" && !has_modifier(**member, "static"))
        .flat_map(|field| children(*field))
        .filter_map(|part| part.child_by_field_name("name"))
        .map(|name| file.text_of(name))
        .collect();
    walk(member, |node| {
        if node.kind() != "assignment_expression" {
            return;
        }
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else { return };
        let written = file.text_of(left);
        if fields.contains(&written.strip_prefix("this.").unwrap_or(written)) {
            values.push(right);
        }
    });
}

fn managed(file: &SourceFile, class: Node) -> bool {
    let name = class.child_by_field_name("name").map(|name| file.text_of(name)).unwrap_or_default();
    let factory_bean = class.child_by_field_name("interfaces").is_some_and(|list| file.text_of(list).contains("FactoryBean"));
    annotated(file, class, STEREOTYPES) && !factory_bean && !FACTORY_NAMES.iter().any(|end| name.ends_with(end))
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
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        if !super::in_main(project, &file.path) || !STEREOTYPES.iter().any(|name| file.text.contains(name)) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |class| {
            if class.kind() != "class_declaration" || !managed(file, class) {
                return;
            }
            let Some(body) = class.child_by_field_name("body") else { return };
            let class_name = class.child_by_field_name("name").map(|name| file.text_of(name)).unwrap_or_default();
            for value in kept(file, body) {
                let Some(client) = built(file, &resolver, value)
                    .filter(|client| !class_name.ends_with(simple(client)) && !accepted(file, body, client)) else { continue };
                out.push(Finding {
                    file: file.path.clone(),
                    line: file.line(value),
                    column: file.column(value),
                    rule: ID.to_string(),
                    message: format!(
                        "This class builds its own `{}`, so no test or configuration can give it another one. Take it \
                         as a constructor parameter.",
                        simple(client)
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
