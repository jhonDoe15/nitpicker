//! `InfrastructureTypes.java`: whether a type a contract names is persistence or transport.
use super::super::layers::Roles;
use super::super::Classes;

pub const PERSISTENCE: &str = "persistence";
pub const TRANSPORT: &str = "transport";
const MORE_PERSISTENCE_TYPES: &[&str] = &[
    "jakarta.persistence.EntityTransaction",
    "javax.persistence.EntityTransaction",
    "jakarta.persistence.Query",
    "javax.persistence.Query",
    "org.hibernate.SharedSessionContract",
    "org.hibernate.SessionFactory",
    "java.sql.Connection",
    "java.sql.Statement",
    "java.sql.ResultSet",
    "io.r2dbc.spi.Connection",
    "io.r2dbc.spi.ConnectionFactory",
    "com.mongodb.client.MongoDatabase",
    "com.mongodb.client.MongoCollection",
    "com.mongodb.session.ClientSession",
    "com.mongodb.reactivestreams.client.MongoDatabase",
    "com.mongodb.reactivestreams.client.MongoCollection",
    "org.jooq.DSLContext",
];
const OUTBOUND_REQUEST: &str = "org.springframework.http.RequestEntity";
const REQUEST_TYPES: &[&str] = &[
    "jakarta.servlet.ServletRequest",
    "javax.servlet.ServletRequest",
    "org.springframework.web.server.ServerWebExchange",
    "org.springframework.web.reactive.function.server.ServerRequest",
    "jakarta.ws.rs.container.ContainerRequestContext",
    "javax.ws.rs.container.ContainerRequestContext",
    "io.micronaut.http.HttpRequest",
    "io.vertx.ext.web.RoutingContext",
];
const TRANSPORT_TYPES: &[&str] = &[
    "jakarta.servlet.ServletResponse",
    "javax.servlet.ServletResponse",
    "jakarta.servlet.http.HttpSession",
    "javax.servlet.http.HttpSession",
    "jakarta.servlet.http.Part",
    "javax.servlet.http.Part",
    "org.springframework.http.server.ServerHttpRequest",
    "org.springframework.http.server.ServerHttpResponse",
    "org.springframework.http.server.reactive.ServerHttpRequest",
    "org.springframework.http.server.reactive.ServerHttpResponse",
    "org.springframework.web.context.request.WebRequest",
    "org.springframework.web.multipart.MultipartFile",
    "org.springframework.web.reactive.function.server.ServerResponse",
    "org.springframework.http.HttpEntity",
    "jakarta.ws.rs.core.Response",
    "javax.ws.rs.core.Response",
    "io.micronaut.http.HttpResponse",
];

/// Persistence for data access, transport for an inbound request or response; none for anything else, an outbound
/// `RequestEntity` among them.
pub fn kind_of(classes: &Classes, roles: &Roles, name: &str) -> Option<&'static str> {
    if roles.is_data_access(classes, name) || MORE_PERSISTENCE_TYPES.iter().any(|kind| classes.assignable(name, kind)) {
        return Some(PERSISTENCE);
    }
    let inbound = is_request(classes, name) || TRANSPORT_TYPES.iter().any(|kind| classes.assignable(name, kind));
    (inbound && !classes.assignable(name, OUTBOUND_REQUEST)).then_some(TRANSPORT)
}

pub fn is_request(classes: &Classes, name: &str) -> bool {
    REQUEST_TYPES.iter().any(|kind| classes.assignable(name, kind))
}
