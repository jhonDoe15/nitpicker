//! `HttpClientWithoutBootBuilder` (#5062): set-up code of a Spring Boot application with Actuator or tracing gives an
//! HTTP client its own timeouts but does not build it from Boot's builder, so the client gets no observation or
//! customizer. A client without timeouts, or built per call, is left to the `SpringHttpClient*` rules, so one
//! construction gets one finding. A file that handles observation, customizers or interceptors itself is left alone.
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::helpers::{annotation_names, has_modifier, report};
use crate::java::types::expr::Receiver;
use crate::java::types::index::TypeIndex;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use tree_sitter::Node;

pub const ID: &str = "HttpClientWithoutBootBuilder";

const INSTRUMENTED: &[&str] = &[
    "org.springframework.boot.actuate.endpoint.annotation.Endpoint",
    "io.micrometer.tracing.Tracer",
];
/// What shows that the application instruments or customizes its clients here.
const HANDLED: &[&str] = &[
    "ObservationRegistry",
    "observationRegistry",
    "ObservationConvention",
    "observationConvention",
    "ClientCustomizer",
    "TemplateCustomizer",
    "BuilderConfigurer",
    "Interceptor",
    "interceptor",
    ".configure(",
];
/// Classes whose own calls are kept out of the application's metrics and traces on purpose.
const OUTSIDE_TELEMETRY: &[&str] = &["Exporter", "Sender", "HealthIndicator"];
const TYPE_DECLARATIONS: &[&str] = &[
    "class_declaration",
    "record_declaration",
    "enum_declaration",
    "interface_declaration",
];
/// A reactive application has no auto-configured blocking builder.
const REACTIVE: &str = "org.springframework.web.reactive.DispatcherHandler";
const SERVLET: &str = "org.springframework.web.servlet.DispatcherServlet";
/// Starters that instrument client beans after they are built.
const INSTRUMENTS_BEANS: &[&str] = &[
    "org.springframework.cloud.sleuth.Tracer",
    "io.opentelemetry.instrumentation.spring.autoconfigure.OpenTelemetryAutoConfiguration",
];
const STEREOTYPES: &[&str] = &[
    "Component",
    "Service",
    "Repository",
    "Controller",
    "RestController",
    "Configuration",
];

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
        configured: [
            "org.springframework.boot.web.client.RestTemplateBuilder",
            "org.springframework.boot.restclient.RestTemplateBuilder",
        ],
    },
];

pub struct HttpClientWithoutBootBuilder;

fn annotated(file: &SourceFile, node: Node, names: &[&str]) -> bool {
    annotation_names(file, node)
        .iter()
        .any(|found| names.contains(&found.rsplit('.').next().unwrap_or(found)))
}

fn outside_telemetry(file: &SourceFile, class: Node) -> bool {
    ["interfaces", "superclass"]
        .iter()
        .filter_map(|part| class.child_by_field_name(part))
        .any(|part| OUTSIDE_TELEMETRY.iter().any(|name| file.text_of(part).contains(name)))
}

/// Whether the node is set-up code of the application context: a `@Bean` method, or an instance field, initializer
/// or constructor of a stereotype class. A `@Bean` method that declares a builder replaces Boot's on purpose.
fn set_up(file: &SourceFile, node: Node) -> bool {
    let mut current = parent(node);
    let mut bean = false;
    while let Some(at) = current {
        match at.kind() {
            "method_declaration" => {
                let builder = at
                    .child_by_field_name("type")
                    .is_some_and(|kind| file.text_of(kind).ends_with("Builder"));
                if builder || !annotated(file, at, &["Bean"]) {
                    return false;
                }
                bean = true;
            }
            "field_declaration" if has_modifier(at, "static") => return false,
            "static_initializer" | "object_creation_expression" => return false,
            kind if TYPE_DECLARATIONS.contains(&kind) => {
                return kind == "class_declaration"
                    && !outside_telemetry(file, at)
                    && (bean || annotated(file, at, STEREOTYPES));
            }
            _ => {}
        }
        current = parent(at);
    }
    false
}

/// Whether a builder chain sets the request factory or connector, which is where timeouts go.
fn sets_transport(file: &SourceFile, node: Node) -> bool {
    let mut at = node;
    while let Some(up) = parent(at).filter(|up| {
        up.kind() == "method_invocation"
            && up
                .child_by_field_name("object")
                .is_some_and(|object| object.id() == at.id())
    }) {
        let name = up
            .child_by_field_name("name")
            .map(|name| file.text_of(name))
            .unwrap_or_default();
        if matches!(name, "requestFactory" | "clientConnector") {
            return true;
        }
        at = up;
    }
    false
}

/// The client that the node builds by hand with its own timeouts, with the call as written.
fn built<'f>(
    file: &'f SourceFile,
    resolver: &Resolver,
    index: &TypeIndex,
    node: Node,
) -> Option<(&'static Client, &'f str)> {
    let arguments = node.child_by_field_name("arguments")?;
    let given: Vec<Node> = children(arguments)
        .into_iter()
        .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
        .collect();
    let class = match node.kind() {
        "object_creation_expression" => {
            let written = node.child_by_field_name("type")?;
            let class = resolver
                .class_name(node, file.text_of(written))
                .filter(|class| class.ends_with(".RestTemplate"))?;
            let factory_given = given.len() == 1 && file.text_of(given[0]).to_ascii_lowercase().contains("factory");
            if !(factory_given || given.is_empty() && file.text.contains(".setRequestFactory(")) {
                return None;
            }
            class
        }
        "method_invocation" => {
            let name = file.text_of(node.child_by_field_name("name")?);
            let Receiver::Static(class) = resolver.receiver(node.child_by_field_name("object")?)? else {
                return None;
            };
            if name != "builder" || !given.is_empty() || !sets_transport(file, node) {
                return None;
            }
            class
        }
        _ => return None,
    };
    let client = CLIENTS.iter().find(|client| client.class == class)?;
    let reactive = index.seen(REACTIVE) && !index.seen(SERVLET) && !class.ends_with(".WebClient");
    (!reactive && client.configured.iter().any(|name| index.seen(name))).then(|| {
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
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !super::in_main(project, &file.path)
            || !["RestClient", "WebClient", "RestTemplate"]
                .iter()
                .any(|name| file.text.contains(name))
            || !INSTRUMENTED.iter().any(|name| project.index.seen(name))
            || INSTRUMENTS_BEANS.iter().any(|name| project.index.seen(name))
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
            let Some((client, written)) = built(file, &resolver, &project.index, node) else {
                return;
            };
            if set_up(file, node) {
                let message = format!(
                    "`{written}` builds a client that Spring Boot does not instrument or customize, so its calls are missing from \
                     metrics and traces. Build it from an injected `{}` and set the timeouts there.",
                    client.builder
                );
                report(out, file, node, ID, message);
            }
        });
    }
}
