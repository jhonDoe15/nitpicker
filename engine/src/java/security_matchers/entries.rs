//! The matcher and access pairs of an authorization chain, in the order they are registered.
use super::access::Access;
use super::values::Constants;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use tree_sitter::Node;

const MATCHERS: [&str; 4] = ["requestMatchers", "antMatchers", "mvcMatchers", "pathMatchers"];
const AUTHORIZERS: [&str; 3] = ["authorizeHttpRequests", "authorizeRequests", "authorizeExchange"];
const BRANCHING: [&str; 8] = [
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "ternary_expression",
    "try_statement",
    "catch_clause",
];
const CASES: [&str; 2] = ["switch_rule", "switch_block_statement_group"];
const HTTP_METHODS: [&str; 8] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "TRACE"];
const SCOPES: [&str; 3] = ["lambda_expression", "method_declaration", "constructor_declaration"];

pub struct Entry<'t> {
    pub at: Node<'t>,
    pub registry: (usize, String),
    pub matcher: String,
    /// The first argument when it is not a path, such as the HTTP method; none matches every method.
    pub method: Option<String>,
    pub patterns: Vec<String>,
    pub access: Access,
    pub written: String,
}

fn name_of<'f>(file: &'f SourceFile, call: Node) -> &'f str {
    call.child_by_field_name("name").map_or("", |name| file.text_of(name))
}

fn arguments<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    call.child_by_field_name("arguments").map_or_else(Vec::new, |list| {
        named_children(list)
            .into_iter()
            .filter(|argument| !argument.kind().ends_with("comment"))
            .collect()
    })
}

/// `HttpMethod.GET` and a statically imported `GET` name one method; any other expression stands for itself.
fn method_of(argument: &str) -> String {
    let name = argument.rsplit('.').next().unwrap_or(argument);
    if HTTP_METHODS.contains(&name) {
        name.to_string()
    } else {
        argument.to_string()
    }
}

/// The object the chain of a matcher call starts from: the nearest `authorize...` call, or what it begins with,
/// taken anew after each assignment to it.
fn registry_of(file: &SourceFile, matcher: Node) -> (usize, String) {
    let scope = std::iter::successors(parent(matcher), |node| parent(*node)).find(|node| SCOPES.contains(&node.kind()));
    let start = scope.map_or(0, |node| node.start_byte());
    let mut root = matcher;
    while let Some(object) = root.child_by_field_name("object") {
        if object.kind() == "method_invocation" && AUTHORIZERS.contains(&name_of(file, object)) {
            return (start, format!("call at {}", object.start_byte()));
        }
        root = object;
    }
    if root == matcher {
        return (start, String::new());
    }
    let name = file.text_of(root);
    let mut assigned = 0;
    if let Some(scope) = scope {
        walk(scope, |node| {
            let target = node
                .child_by_field_name("left")
                .filter(|_| node.kind() == "assignment_expression");
            if target.is_some_and(|left| file.text_of(left) == name) && node.start_byte() < matcher.start_byte() {
                assigned = assigned.max(node.start_byte());
            }
        });
    }
    (start, format!("{name} {assigned}"))
}

pub fn entry_of<'t>(file: &SourceFile, constants: &Constants<'t>, matcher: Node<'t>) -> Option<Entry<'t>> {
    let name = name_of(file, matcher);
    if !MATCHERS.contains(&name) {
        return None;
    }
    let decides = parent(matcher)
        .filter(|call| call.kind() == "method_invocation" && call.child_by_field_name("object") == Some(matcher))?;
    let access = Access::of(file, constants, name_of(file, decides), &arguments(decides))?;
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
    let list = arguments(decides)
        .iter()
        .map(|argument| file.text_of(*argument))
        .collect::<Vec<_>>()
        .join(", ");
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

/// Whether the earlier entry is registered on every path that registers the later one: each branch around it is
/// around the later one too.
pub fn always_before(earlier: Node, later: Node) -> bool {
    std::iter::successors(parent(earlier), |node| parent(*node))
        .take_while(|node| !SCOPES.contains(&node.kind()))
        .filter(|node| {
            CASES.contains(&node.kind()) || parent(*node).is_some_and(|above| BRANCHING.contains(&above.kind()))
        })
        .all(|node| node.start_byte() <= later.start_byte() && later.end_byte() <= node.end_byte())
}
