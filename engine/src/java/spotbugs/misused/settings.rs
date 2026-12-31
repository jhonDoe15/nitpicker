//! FindSecBugs' detectors of an unsafe setting written out in the code, measured on test code. A setting is a
//! compile-time constant at the call, a `final` local too, unless the pattern says otherwise.
//! - LDAP_ANONYMOUS (AnonymousLdapDetector, priority 3): any call or `new` that is handed the constant
//!   `java.naming.security.authentication` and right after it the constant `none`, whatever the method, on the line in
//!   effect where `none` is written. Once per method.
//! - PERMISSIVE_CORS (PermissiveCORSDetector, priority 1): `addHeader` or `setHeader` written against the `javax` or
//!   `jakarta` `HttpServletResponse`, with the name `Access-Control-Allow-Origin` in any case and a value that holds
//!   `*` or is `null` in any case; both may come from a local. A value that is no constant is judged by the taint layer
//!   (`taint::injection`).
//! - PERMISSIVE_CORS (CorsRegistryCORSDetector, priority 1): Spring's `CorsRegistration.allowedOrigins` with `*` as
//!   one of the origins written in the call.
//!
//! The CORS findings come once per line and method.
use super::super::crypto::values::{Held, held};
use super::super::dumb::numbers::values::local_value;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::{after, line as invoke_line};
use super::super::{Context, place};
use crate::engine::source::{ancestor, children, parent};
use crate::java::helpers::{arguments, has_modifier};
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const LDAP: &str = "LDAP_ANONYMOUS";
pub const CORS: &str = "PERMISSIVE_CORS";
pub const PATTERNS: &[&str] = &[LDAP, CORS];
/// The texts one of which a file must hold to be looked at. A file that takes both the name and `none` of an anonymous
/// bind from constants of its own naming in another file holds none of them.
pub const MARKS: &[&str] = &[
    "none",
    "SECURITY_AUTHENTICATION",
    "java.naming.security",
    "Header",
    "allowedOrigins",
];
const AUTHENTICATION: &str = "java.naming.security.authentication";
const RESPONSES: &[&str] = &[
    "javax.servlet.http.HttpServletResponse",
    "jakarta.servlet.http.HttpServletResponse",
];
const REGISTRATION: &str = "org.springframework.web.servlet.config.annotation.CorsRegistration";

fn uncast(node: Node<'_>) -> Node<'_> {
    let inner = unwrap(node);
    match inner.kind() {
        "cast_expression" => inner.child_by_field_name("value").map_or(inner, uncast),
        _ => inner,
    }
}

/// The value of a `final` local variable, which javac takes for a constant when the value is one.
fn fixed_local<'t>(context: &Context, node: Node<'t>) -> Option<Node<'t>> {
    let value = local_value(context, node)?;
    let declaration = ancestor(value, &["local_variable_declaration"])?;
    let declared = parent(value).and_then(parent) == Some(declaration);
    (declared && has_modifier(declaration, "final")).then_some(value)
}

fn is_text(context: &Context, node: Node, wanted: &str) -> bool {
    let node = uncast(node);
    let resolver = context.resolver;
    let constant = resolver
        .constant_string(node)
        .or_else(|| resolver.constant_string(fixed_local(context, node)?));
    constant.as_deref() == Some(wanted)
}

/// The value of an origin header that lets every site read the answer.
fn open(origin: &str) -> bool {
    origin.contains('*') || origin.eq_ignore_ascii_case("null")
}

fn opens_header(context: &Context, own: &str, call: Node) -> bool {
    let [name, value] = arguments(call)[..] else {
        return false;
    };
    let text = |node: Node| match held(context, node) {
        Held::Text(text) => Some(text),
        _ => None,
    };
    text(name).is_some_and(|name| name.eq_ignore_ascii_case("Access-Control-Allow-Origin"))
        && text(value).is_some_and(|value| open(&value))
        && written_owner(context, own, call).is_some_and(|owner| RESPONSES.contains(&owner.as_str()))
}

/// The elements of an array written out in an argument, or the argument itself.
fn written(argument: Node<'_>) -> Vec<Node<'_>> {
    let array = match argument.kind() {
        "array_creation_expression" => argument.child_by_field_name("value"),
        _ => None,
    };
    array.map_or_else(|| vec![argument], children)
}

fn opens_registry(context: &Context, own: &str, call: Node) -> bool {
    let origins = arguments(call).into_iter().flat_map(written);
    origins.into_iter().any(|origin| is_text(context, origin, "*"))
        && written_owner(context, own, call).as_deref() == Some(REGISTRATION)
}

/// The `none` of an anonymous bind: it follows the name of the setting right away among the receiver and the arguments
/// of a call.
fn anonymous<'t>(context: &Context, node: Node<'t>) -> Option<Node<'t>> {
    let receiver = node
        .child_by_field_name("object")
        .filter(|_| node.kind() == "method_invocation");
    let given: Vec<Node> = receiver.into_iter().chain(arguments(node)).collect();
    let pair = given
        .windows(2)
        .find(|pair| is_text(context, pair[1], "none") && is_text(context, pair[0], AUTHENTICATION))?;
    Some(pair[1])
}

fn unsafe_setting(context: &Context, own: &str, node: Node) -> Option<(&'static str, usize, &'static str, u8)> {
    if let Some(none) = anonymous(context, node) {
        return Some((LDAP, after(context, none), "Anonymous LDAP bind", 3));
    }
    let opens = match context.text(node.child_by_field_name("name")?) {
        "addHeader" | "setHeader" => opens_header(context, own, node),
        "allowedOrigins" => opens_registry(context, own, node),
        _ => false,
    };
    let message = "The program defines an overly permissive Cross-Origin Resource Sharing (CORS) policy";
    opens.then(|| (CORS, invoke_line(context, node), message, 1))
}

pub fn check(context: &Context, own: &str, method: &Compiled) {
    if !context.wants(PATTERNS) {
        return;
    }
    let mut found = Vec::new();
    for node in method
        .nodes
        .iter()
        .copied()
        .filter(|node| matches!(node.kind(), "method_invocation" | "object_creation_expression"))
    {
        let Some((pattern, line, message, priority)) = unsafe_setting(context, own, node) else {
            continue;
        };
        if found.contains(&(pattern, line)) || (pattern == LDAP && found.iter().any(|(known, _)| *known == LDAP)) {
            continue;
        }
        found.push((pattern, line));
        context.report_listed(
            pattern,
            node,
            line,
            message.to_string(),
            place::function(&method.label),
            priority,
            Vec::new(),
        );
    }
}
