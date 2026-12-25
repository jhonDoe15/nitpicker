//! A digest compared with the value a manifest or file metadata publishes. Anyone can read the expected value, so
//! the time the comparison takes tells nobody anything.
use crate::engine::source::{children, named_children};
use crate::java::flow::cfg::unwrap;
use crate::java::spotbugs::Context;
use crate::java::spotbugs::statements::random::words;
use crate::java::types::expr::Binding;
use tree_sitter::Node;

/// Words that name the published description of a file or artifact.
const PUBLISHED: &[&str] = &["manifest", "metadata"];
/// Words that name a value an attacker must not learn, wherever it is kept, without a plural `s`.
const SECRET: &[&str] = &[
    "password",
    "passwd",
    "passcode",
    "pwd",
    "pin",
    "secret",
    "token",
    "key",
    "apikey",
    "signature",
    "sig",
    "hmac",
    "mac",
    "credential",
    "auth",
    "otp",
    "code",
    "nonce",
    "salt",
    "csrf",
    "cookie",
    "session",
    "user",
    "account",
];
/// Words that name a holder that looks a value up, which publishes nothing.
const LOOKUP: &[&str] = &["repository", "repo", "service", "dao", "store", "client"];

fn named(context: &Context, node: Node) -> Vec<String> {
    let mut found = Vec::new();
    crate::engine::source::walk(node, |part| {
        if matches!(part.kind(), "identifier" | "type_identifier" | "string_fragment") {
            found.extend(words(context.text(part)));
        }
    });
    found
}

/// The value the local variable is declared with, or the expression itself.
fn declared<'a>(context: &Context<'a>, node: Node<'a>) -> Node<'a> {
    let node = unwrap(node);
    if node.kind() != "identifier"
        || !matches!(
            context.resolver.binding(node, context.text(node)),
            Some(Binding::Local(_))
        )
    {
        return node;
    }
    let name = context.text(node);
    let mut scope = crate::engine::source::ancestor(
        node,
        &["method_declaration", "constructor_declaration", "lambda_expression"],
    );
    let mut values = Vec::new();
    if let Some(body) = scope.take() {
        crate::engine::source::walk(body, |part| {
            let written = match part.kind() {
                "variable_declarator" => (part.child_by_field_name("name"), part.child_by_field_name("value")),
                "assignment_expression" => (part.child_by_field_name("left"), part.child_by_field_name("right")),
                _ => return,
            };
            if let (Some(target), Some(value)) = written {
                if context.text(target) == name {
                    values.push(value);
                }
            }
        });
    }
    match values.as_slice() {
        [only] => unwrap(*only),
        _ => node,
    }
}

/// Whether the expression reads a member of a manifest or of file metadata.
fn published(context: &Context, node: Node) -> bool {
    let holder = match node.kind() {
        "method_invocation" | "field_access" => node.child_by_field_name("object"),
        _ => None,
    };
    holder.is_some_and(|holder| {
        let words = named(context, holder);
        words.iter().any(|word| PUBLISHED.contains(&word.as_str()))
            && !words.iter().any(|word| LOOKUP.contains(&word.as_str()))
    })
}

fn secret(word: &str) -> bool {
    SECRET.contains(&word) || word.strip_suffix('s').is_some_and(|one| SECRET.contains(&one))
}

/// Whether one side of the comparison is published and nothing about it names a secret.
pub fn compares_published<'a>(context: &Context<'a>, call: Node<'a>) -> bool {
    let mut sides: Vec<Node> = call
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default();
    sides.retain(|side| !children(*side).is_empty() || side.kind() == "identifier");
    if sides.len() < 2 {
        sides.extend(call.child_by_field_name("object"));
    }
    let resolved: Vec<Node> = sides.iter().map(|side| declared(context, *side)).collect();
    let method = crate::engine::source::ancestor(call, &["method_declaration"])
        .and_then(|method| method.child_by_field_name("name"));
    let mut written = sides.iter().chain(&resolved).copied().chain(method);
    let hidden = written.any(|node| named(context, node).iter().any(|word| secret(word)));
    !hidden && resolved.iter().any(|side| published(context, *side))
}
