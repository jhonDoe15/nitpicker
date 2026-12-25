//! The one list of each kind of moment at which framework code runs. A rule asks `Moment` questions instead of
//! spelling its own list; the lists the ported tools keep for parity (Error Prone, NullAway, PMD) stay theirs.
use super::Moment;

/// A method that makes a bean; its `initMethod` names a method that runs as `post-construct`.
pub const BEAN: &str = "org.springframework.context.annotation.Bean";

/// Annotations whose method runs once while the container builds the bean, before it is published.
pub const INIT_ANNOTATIONS: &[&str] = &[
    "jakarta.annotation.PostConstruct",
    "javax.annotation.PostConstruct",
    BEAN,
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
    "jakarta.annotation.Resource",
    "javax.annotation.Resource",
];

/// The lifecycle callbacks among them: what runs after injection, on the finished bean.
pub const POST_CONSTRUCT_ANNOTATIONS: &[&str] = &["jakarta.annotation.PostConstruct", "javax.annotation.PostConstruct"];

/// Annotations that mark a field the container writes once, before the bean is published.
pub const INJECTED_FIELD_ANNOTATIONS: &[&str] = &[
    "org.springframework.beans.factory.annotation.Autowired",
    "org.springframework.beans.factory.annotation.Value",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
    "jakarta.annotation.Resource",
    "javax.annotation.Resource",
];

/// A class whose fields the container binds from configuration, through their setters, at start-up.
pub const BOUND_PROPERTIES: &[&str] = &["org.springframework.boot.context.properties.ConfigurationProperties"];

/// (supertype, method name, parameter count) of the methods the container calls once on a finished bean.
pub const POST_CONSTRUCT_METHODS: &[(&str, &str, usize)] = &[(
    "org.springframework.beans.factory.InitializingBean",
    "afterPropertiesSet",
    0,
)];

/// (supertype, method name, parameter count) of the hooks that run once, on one thread, when the application has
/// started (Play 1 runs its plugins' start hooks again after a reload in development, still on one thread).
pub const STARTUP_METHODS: &[(&str, &str, usize)] = &[
    ("org.springframework.boot.ApplicationRunner", "run", 1),
    ("org.springframework.boot.CommandLineRunner", "run", 1),
    (
        "org.springframework.beans.factory.SmartInitializingSingleton",
        "afterSingletonsInstantiated",
        0,
    ),
    ("play.PlayPlugin", "onApplicationStart", 0),
    ("play.PlayPlugin", "afterApplicationStart", 0),
];

/// The events an `@EventListener` method can take that fire once, at start-up.
pub const STARTUP_EVENTS: &[&str] = &[
    "org.springframework.boot.context.event.ApplicationReadyEvent",
    "org.springframework.boot.context.event.ApplicationStartedEvent",
    "org.springframework.context.event.ContextRefreshedEvent",
];

pub const EVENT_LISTENER: &str = "org.springframework.context.event.EventListener";

pub const SHUTDOWN_ANNOTATIONS: &[&str] = &["jakarta.annotation.PreDestroy", "javax.annotation.PreDestroy"];

/// (supertype, method name, parameter count) of the methods that run when the owner is shut down.
pub const SHUTDOWN_METHODS: &[(&str, &str, usize)] = &[
    ("org.springframework.beans.factory.DisposableBean", "destroy", 0),
    ("java.lang.AutoCloseable", "close", 0),
    ("org.springframework.context.Lifecycle", "stop", 0),
];

/// The events an `@EventListener` method can take that fire once, at shutdown.
pub const SHUTDOWN_EVENTS: &[&str] = &["org.springframework.context.event.ContextClosedEvent"];

pub const SCHEDULED_ANNOTATIONS: &[&str] = &[
    "org.springframework.scheduling.annotation.Scheduled",
    "org.springframework.scheduling.annotation.Schedules",
];

/// Methods a message broker calls once per message.
pub const LISTENER_ANNOTATIONS: &[&str] = &[
    "org.springframework.kafka.annotation.KafkaListener",
    "org.springframework.kafka.annotation.KafkaHandler",
    "org.springframework.amqp.rabbit.annotation.RabbitListener",
    "org.springframework.amqp.rabbit.annotation.RabbitHandler",
    "org.springframework.jms.annotation.JmsListener",
    "io.awspring.cloud.sqs.annotation.SqsListener",
    "io.awspring.cloud.messaging.listener.annotation.SqsListener",
    "org.springframework.cloud.stream.annotation.StreamListener",
    "org.springframework.pulsar.annotation.PulsarListener",
];

/// Methods the web layer calls once per request (the composed `@GetMapping` and friends carry `@RequestMapping`).
pub const REQUEST_ANNOTATIONS: &[&str] = &[
    "org.springframework.web.bind.annotation.RequestMapping",
    "org.springframework.messaging.handler.annotation.MessageMapping",
    "org.springframework.graphql.data.method.annotation.SchemaMapping",
    "org.springframework.graphql.data.method.annotation.BatchMapping",
];

/// (supertype, method name, parameter count) of health probes, which must turn any failure into a status.
pub const HEALTH_METHODS: &[(&str, &str, usize)] = &[
    ("org.springframework.boot.actuate.health.HealthIndicator", "health", 0),
    (
        "org.springframework.boot.actuate.health.ReactiveHealthIndicator",
        "health",
        0,
    ),
    (
        "org.springframework.boot.actuate.health.AbstractHealthIndicator",
        "doHealthCheck",
        1,
    ),
    (
        "org.springframework.boot.actuate.health.AbstractReactiveHealthIndicator",
        "doHealthCheck",
        1,
    ),
    (
        "org.springframework.boot.health.contributor.HealthIndicator",
        "health",
        0,
    ),
    (
        "org.springframework.boot.health.contributor.AbstractHealthIndicator",
        "doHealthCheck",
        1,
    ),
];

/// What a method declares that the moments are read from.
pub struct Declared<'d> {
    pub name: &'d str,
    pub parameters: usize,
    pub is_static: bool,
    /// The annotations on the method, by full name, each with the annotations on its own type.
    pub annotations: &'d [Vec<String>],
    /// The full names of the classes an `@EventListener` method listens to: its parameter type, or `classes`.
    pub events: &'d [String],
}

fn hooked(hooks: &[(&str, &str, usize)], method: &Declared, is_a: &dyn Fn(&str) -> bool) -> bool {
    !method.is_static
        && hooks
            .iter()
            .any(|(owner, name, parameters)| *name == method.name && *parameters == method.parameters && is_a(owner))
}

fn marked(method: &Declared, names: &[&str]) -> bool {
    method
        .annotations
        .iter()
        .any(|carried| carried.iter().any(|name| names.contains(&name.as_str())))
}

fn listens(method: &Declared, events: &[&str]) -> bool {
    marked(method, &[EVENT_LISTENER])
        && !method.events.is_empty()
        && method.events.iter().all(|event| events.contains(&event.as_str()))
}

/// The moments a method of a class runs at, from what it declares; `is_a` tells whether the class is the given type.
pub fn moments_of(method: &Declared, is_a: &dyn Fn(&str) -> bool) -> Vec<Moment> {
    let post_construct = marked(method, POST_CONSTRUCT_ANNOTATIONS) || hooked(POST_CONSTRUCT_METHODS, method, is_a);
    let mut found = Vec::new();
    if post_construct {
        found.push(Moment::PostConstruct);
    }
    if post_construct || marked(method, INIT_ANNOTATIONS) {
        found.push(Moment::Init);
    }
    if hooked(STARTUP_METHODS, method, is_a) || listens(method, STARTUP_EVENTS) {
        found.push(Moment::Startup);
    }
    if marked(method, SHUTDOWN_ANNOTATIONS)
        || hooked(SHUTDOWN_METHODS, method, is_a)
        || listens(method, SHUTDOWN_EVENTS)
    {
        found.push(Moment::Shutdown);
    }
    if marked(method, SCHEDULED_ANNOTATIONS) {
        found.push(Moment::Scheduled);
    }
    if marked(method, LISTENER_ANNOTATIONS)
        || (marked(method, &[EVENT_LISTENER])
            && !found.contains(&Moment::Startup)
            && !found.contains(&Moment::Shutdown))
    {
        found.push(Moment::Listener);
    }
    if marked(method, REQUEST_ANNOTATIONS) {
        found.push(Moment::Request);
    }
    if hooked(HEALTH_METHODS, method, is_a) {
        found.push(Moment::Health);
    }
    found
}

/// Calls that ask whether the worker running a loop has been told to stop: a loop whose every exit tests only these
/// or a boolean field (`while (running)`, `while (!executor.isShutdown())`) runs for the life of its worker.
pub const STOP_SIGNALS: &[&str] = &[
    "isShutdown",
    "isTerminated",
    "isInterrupted",
    "interrupted",
    "isCancelled",
    "isRunning",
    "isStopped",
    "isClosed",
    "isAlive",
];

/// Whether a method is the body a worker thread runs: `run()` of a `Runnable` or `Thread`, which takes nothing and
/// returns nothing.
pub fn worker_body(name: &str, takes_and_returns_nothing: bool) -> bool {
    name == "run" && takes_and_returns_nothing
}

/// Whether a stop-signal call is the JDK's or the framework's rather than a project's own method of the same name
/// (packages in dotted or internal form).
pub fn signal_owner(owner: &str) -> bool {
    ["java.", "java/", "javax.", "javax/", "jakarta.", "jakarta/"]
        .iter()
        .any(|prefix| owner.starts_with(prefix))
}

/// The flag type whose `get()` reads a stop signal.
pub const ATOMIC_FLAG: &str = "java.util.concurrent.atomic.AtomicBoolean";

/// Calls that start a worker running the lambda handed to them.
pub const WORKER_STARTS: &[&str] = &[
    "submit",
    "execute",
    "runAsync",
    "startVirtualThread",
    "start",
    "unstarted",
];
