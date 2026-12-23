//! `HttpClientWithoutBootBuilder` (#5062): a Spring-managed class of a Boot application with Actuator or tracing
//! builds an HTTP client with a static factory, so the client gets no observation, customizer or configured timeout.
//! A file that handles observation or customizers itself is left alone.
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::helpers::{annotation_names, has_modifier, report};
use crate::java::types::expr::Receiver;
use crate::java::types::index::TypeIndex;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use tree_sitter::Node;

pub const ID: &str = "HttpClientWithoutBootBuilder";

const INSTRUMENTED: &[&str] = &["org.springframework.boot.actuate.endpoint.annotation.Endpoint", "io.micrometer.tracing.Tracer"];
/// What shows that the application instruments or customizes its clients here.
const HANDLED: &[&str] =
    &["ObservationRegistry", "observationRegistry", "ObservationConvention", "observationConvention", "ClientCustomizer", "TemplateCustomizer", "BuilderConfigurer"];
const STEREOTYPES: &[&str] = &["Component", "Service", "Repository", "Controller", "RestController", "Configuration"];

struct Client {
    class: &'static str,
    builder: &'static str,
    /// A class that is there when Boot auto-configures the builder, in Boot 3 and in Boot 4.
    configured: [&'static str; 2],
}

const CLIENTS: &[Client] = &[
    Client {
        class: "org.springframework.web.client.RestClient",
        builder: "RestClient.Builder",
        configured: [
            "org.springframework.boot.autoconfigure.web.client.RestClientAutoConfiguration",
            "org.springframework.boot.restclient.autoconfigure.RestClientAutoConfiguration",
        ],
    },
    Client {
        class: "org.springframework.web.reactive.function.client.WebClient",
        builder: "WebClient.Builder",
        configured: [
            "org.springframework.boot.autoconfigure.web.reactive.function.client.WebClientAutoConfiguration",
            "org.springframework.boot.webclient.autoconfigure.WebClientAutoConfiguration",
        ],
    },
    Client {
        class: "org.springframework.web.client.RestTemplate",
        builder: "RestTemplateBuilder",
        configured: ["org.springframework.boot.web.client.RestTemplateBuilder", "org.springframework.boot.restclient.RestTemplateBuilder"],
    },
];

pub struct HttpClientWithoutBootBuilder;

fn annotated(file: &SourceFile, node: Node, names: &[&str]) -> bool {
    annotation_names(file, node).iter().any(|found| names.contains(&found.rsplit('.').next().unwrap_or(found)))
}

/// Whether the node runs as part of the application context: an instance method or initializer of a stereotype
/// class, or a `@Bean` method. A `@Bean` method that declares a builder replaces Boot's on purpose.
fn managed(file: &SourceFile, node: Node) -> bool {
    let mut current = parent(node);
    let mut method = None;
    while let Some(at) = current {
        match at.kind() {
            "method_declaration" => method = Some(at),
            "class_declaration" => {
                let bean = method.filter(|method| annotated(file, *method, &["Bean"]));
                if let Some(bean) = bean {
                    return !bean.child_by_field_name("type").is_some_and(|kind| file.text_of(kind).ends_with("Builder"));
                }
                return annotated(file, at, STEREOTYPES) && !method.is_some_and(|method| has_modifier(method, "static"));
            }
            "object_creation_expression" => return false,
            _ => {}
        }
        current = parent(at);
    }
    false
}

/// The client that the node builds by hand, with the call as written.
fn built<'f>(file: &'f SourceFile, resolver: &Resolver, index: &TypeIndex, node: Node) -> Option<(&'static Client, &'f str)> {
    let arguments = node.child_by_field_name("arguments")?;
    let given: Vec<Node> = children(arguments).into_iter().filter(|part| part.is_named() && !part.kind().ends_with("comment")).collect();
    let class = match node.kind() {
        "object_creation_expression" if given.is_empty() => {
            let written = node.child_by_field_name("type")?;
            resolver.class_name(node, file.text_of(written)).filter(|class| class.ends_with(".RestTemplate"))?
        }
        "method_invocation" => {
            let name = file.text_of(node.child_by_field_name("name")?);
            let Receiver::Static(class) = resolver.receiver(node.child_by_field_name("object")?)? else { return None };
            // `create(restTemplate)` and `builder(restTemplate)` take over a template that may be instrumented.
            let from_template = given.first().is_some_and(|first| {
                resolver.type_of(*first).is_some_and(|kind| kind.name().ends_with(".RestTemplate"))
            });
            if !matches!(name, "create" | "builder") || from_template || class.ends_with(".RestTemplate") {
                return None;
            }
            class
        }
        _ => return None,
    };
    let client = CLIENTS.iter().find(|client| client.class == class)?;
    client.configured.iter().any(|name| index.seen(name)).then(|| {
        let end = arguments.start_byte();
        (client, file.text[node.start_byte()..end].trim())
    })
}

impl FileRule for HttpClientWithoutBootBuilder {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        if !super::in_main(project, &file.path)
            || !["RestClient", "WebClient", "RestTemplate"].iter().any(|name| file.text.contains(name))
            || !INSTRUMENTED.iter().any(|name| project.index.seen(name))
            || HANDLED.iter().any(|word| file.text.contains(word))
        {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| {
            if !matches!(node.kind(), "method_invocation" | "object_creation_expression") {
                return;
            }
            let Some((client, written)) = built(file, &resolver, &project.index, node) else { return };
            if managed(file, node) {
                let message = format!(
                    "`{written}` builds a client that Spring Boot does not configure, so its calls are missing from metrics and \
                     traces and ignore the configured timeouts. Build it from an injected `{}`.",
                    client.builder
                );
                report(out, file, node, ID, message);
            }
        });
    }
}
