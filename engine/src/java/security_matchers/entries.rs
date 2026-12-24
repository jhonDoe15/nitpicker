//! The matcher and access pairs of an authorization chain, in the order they are registered.
use super::values::Constants;
use crate::engine::source::{SourceFile, named_children, parent};
use tree_sitter::Node;

const MATCHERS: [&str; 4] = ["requestMatchers", "antMatchers", "mvcMatchers", "pathMatchers"];
const AUTHORIZERS: [&str; 3] = ["authorizeHttpRequests", "authorizeRequests", "authorizeExchange"];
const ROLE_CALLS: [&str; 4] = ["hasRole", "hasAnyRole", "hasAuthority", "hasAnyAuthority"];
const PLAIN_CALLS: [&str; 6] = ["permitAll", "denyAll", "authenticated", "fullyAuthenticated", "anonymous", "rememberMe"];
const OTHER_CALLS: [&str; 2] = ["access", "hasIpAddress"];
const CONDITIONAL: [&str; 9] =
    ["if_statement", "switch_expression", "for_statement", "enhanced_for_statement", "while_statement", "do_statement", "ternary_expression", "try_statement", "catch_clause"];
const SCOPES: [&str; 3] = ["lambda_expression", "method_declaration", "constructor_declaration"];

pub struct Entry<'t> {
    pub at: Node<'t>,
    pub registry: (usize, String),
    pub matcher: String,
    /// The first argument when it is not a path, such as the HTTP method; none matches every method.
    pub method: Option<String>,
    pub patterns: Vec<String>,
    pub access: String,
    pub written: String,
}

fn name_of<'f>(file: &'f SourceFile, call: Node) -> &'f str {
    call.child_by_field_name("name").map_or("", |name| file.text_of(name))
}

fn arguments<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    call.child_by_field_name("arguments").map_or_else(Vec::new, |list| named_children(list).into_iter().filter(|argument| !argument.kind().ends_with("comment")).collect())
}

fn method_of(argument: &str) -> String {
    let name = argument.rsplit('.').next().unwrap_or(argument);
    name.to_string()
}

/// `Role.ADMIN.name()` and `"ADMIN"` usually name one authority, so such a reference is read as its last name.
fn constant_name(argument: &str) -> &str {
    let reference = argument.strip_suffix(".name()").unwrap_or(argument);
    reference.rsplit('.').next().unwrap_or(reference)
}

fn access_of<'t>(file: &SourceFile, constants: &Constants<'t>, call: Node<'t>) -> Option<String> {
    let name = name_of(file, call);
    if PLAIN_CALLS.contains(&name) {
        return Some(name.to_string());
    }
    let texts = || arguments(call).iter().map(|argument| file.text_of(*argument)).collect::<Vec<_>>().join(",");
    if OTHER_CALLS.contains(&name) {
        return Some(format!("{name}({})", texts()));
    }
    if !ROLE_CALLS.contains(&name) {
        return None;
    }
    let prefix = if name.ends_with("Role") { "ROLE_" } else { "" };
    let mut wanted = Vec::new();
    for argument in arguments(call) {
        match constants.strings(file, argument) {
            Some(values) => wanted.extend(values.iter().map(|value| format!("{prefix}{value}"))),
            None => wanted.push(format!("{prefix}{}", constant_name(file.text_of(argument)))),
        }
    }
    wanted.sort();
    wanted.dedup();
    Some(format!("authority {}", wanted.join(",")))
}

/// The object the chain of a matcher call starts from: the nearest `authorize...` call, or the name it begins with.
fn registry_of(file: &SourceFile, matcher: Node) -> (usize, String) {
    let scope = std::iter::successors(parent(matcher), |node| parent(*node)).find(|node| SCOPES.contains(&node.kind())).map_or(0, |node| node.start_byte());
    let mut current = matcher.child_by_field_name("object");
    while let Some(object) = current.filter(|object| object.kind() == "method_invocation") {
        if AUTHORIZERS.contains(&name_of(file, object)) {
            return (scope, format!("call at {}", object.start_byte()));
        }
        current = object.child_by_field_name("object");
    }
    (scope, current.map_or_else(String::new, |root| file.text_of(root).to_string()))
}

pub fn entry_of<'t>(file: &SourceFile, constants: &Constants<'t>, matcher: Node<'t>) -> Option<Entry<'t>> {
    let name = name_of(file, matcher);
    if !MATCHERS.contains(&name) {
        return None;
    }
    let decides = parent(matcher).filter(|call| call.kind() == "method_invocation" && call.child_by_field_name("object") == Some(matcher))?;
    let access = access_of(file, constants, decides)?;
    let mut method = None;
    let mut patterns = Vec::new();
    for (at, argument) in arguments(matcher).into_iter().enumerate() {
        match constants.strings(file, argument) {
            Some(values) => patterns.extend(values),
            None if at == 0 => method = Some(method_of(file.text_of(argument))),
            None => {}
        }
    }
    let shown = name_of(file, decides);
    let list = arguments(decides).iter().map(|argument| file.text_of(*argument)).collect::<Vec<_>>().join(", ");
    Some(Entry {
        at: matcher.child_by_field_name("name")?,
        registry: registry_of(file, matcher),
        matcher: name.to_string(),
        method,
        patterns,
        access,
        written: format!("{shown}({list})"),
    })
}

/// Whether the earlier entry is registered on every path that registers the later one.
pub fn always_before(earlier: Node, later: Node) -> bool {
    std::iter::successors(parent(earlier), |node| parent(*node))
        .take_while(|node| !SCOPES.contains(&node.kind()))
        .filter(|node| CONDITIONAL.contains(&node.kind()))
        .all(|node| node.start_byte() <= later.start_byte() && later.end_byte() <= node.end_byte())
}
