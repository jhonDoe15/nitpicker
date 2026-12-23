//! Numbers that only spread load or draw a sample: an index into a list of servers, or a draw compared with a
//! sampling rate. Guessing them gains an attacker nothing.
use super::{Context, stored_in, words};
use crate::engine::source::{ancestor, named_children, parent};
use tree_sitter::Node;

const SERVERS: &[&str] = &[
    "server", "servers", "node", "nodes", "host", "hosts", "instance", "instances", "endpoint", "endpoints", "replica",
    "replicas", "backend", "backends", "broker", "brokers", "peer", "peers", "upstream", "upstreams", "shard", "shards",
    "partition", "partitions", "worker", "workers",
];
const SAMPLING: &[&str] = &["sample", "sampled", "sampling", "rate", "ratio", "percent", "percentage", "probability", "chance", "fraction"];

fn names(context: &Context, node: Node, wanted: &[&str]) -> bool {
    let mut found = false;
    crate::engine::source::walk(node, |part| {
        found |= part.kind() == "identifier" && words(context.text(part)).iter().any(|word| wanted.contains(&word.as_str()));
    });
    found
}

/// Whether the value is an index into a collection of servers, or is compared with a sampling rate.
fn spreads(context: &Context, value: Node) -> bool {
    let mut value = value;
    while let Some(holder) = parent(value) {
        match holder.kind() {
            "parenthesized_expression" | "cast_expression" => value = holder,
            "binary_expression" => {
                let operator = holder.child_by_field_name("operator").map(|found| found.kind());
                if matches!(operator, Some("<" | "<=" | ">" | ">=")) {
                    return ["left", "right"].iter().filter_map(|side| holder.child_by_field_name(side)).any(|side| side.id() != value.id() && names(context, side, SAMPLING));
                }
                value = holder;
            }
            "array_access" => {
                return holder.child_by_field_name("index").is_some_and(|index| index.id() == value.id())
                    && holder.child_by_field_name("array").is_some_and(|array| names(context, array, SERVERS));
            }
            "argument_list" => {
                let Some(call) = parent(holder) else { return false };
                let get = call.child_by_field_name("name").is_some_and(|name| context.text(name) == "get");
                return get && named_children(holder).len() == 1 && call.child_by_field_name("object").is_some_and(|object| names(context, object, SERVERS));
            }
            "variable_declarator" => {
                let Some(name) = holder.child_by_field_name("name") else { return false };
                let Some(body) = ancestor(holder, &["method_declaration", "constructor_declaration", "lambda_expression"]) else { return false };
                return every_use(context, body, context.text(name), name, |used| spreads(context, used));
            }
            _ => return false,
        }
    }
    false
}

/// Whether the variable is used at least once, and every use passes the test.
fn every_use<'a>(context: &Context, scope: Node<'a>, variable: &str, declared: Node<'a>, test: impl Fn(Node<'a>) -> bool) -> bool {
    let mut uses = Vec::new();
    crate::engine::source::walk(scope, |part| {
        let written = parent(part).is_some_and(|holder| {
            let target = match holder.kind() {
                "variable_declarator" => holder.child_by_field_name("name"),
                "assignment_expression" => holder.child_by_field_name("left"),
                "field_access" => parent(holder).filter(|assigned| assigned.kind() == "assignment_expression" && assigned.child_by_field_name("left") == Some(holder)).and(Some(part)),
                _ => None,
            };
            target == Some(part)
        });
        if part.kind() == "identifier" && context.text(part) == variable && part.id() != declared.id() && !written {
            uses.push(part);
        }
    });
    !uses.is_empty() && uses.into_iter().all(test)
}

/// The number a `next..` call draws from the generator, when the node is its receiver.
fn drawn<'a>(context: &Context, generator: Node<'a>) -> Option<Node<'a>> {
    let mut receiver = generator;
    if parent(receiver).is_some_and(|holder| holder.kind() == "field_access" && holder.child_by_field_name("field") == Some(receiver)) {
        receiver = parent(receiver)?;
    }
    let call = parent(receiver).filter(|call| call.kind() == "method_invocation" && call.child_by_field_name("object") == Some(receiver))?;
    call.child_by_field_name("name").is_some_and(|name| context.text(name).starts_with("next")).then_some(call)
}

/// Whether every number drawn from the generator spreads load or samples. A field other files can read is not
/// judged: its other uses are unseen.
pub fn only_spreads_load(context: &Context, node: Node) -> bool {
    if let Some(call) = drawn(context, node) {
        return spreads(context, call);
    }
    let Some(variable) = stored_in(context, node) else { return false };
    if let Some(field) = ancestor(node, &["field_declaration"]) {
        let hidden = named_children(field).into_iter().any(|part| part.kind() == "modifiers" && context.text(part).contains("private"));
        if !hidden {
            return false;
        }
    }
    let Some(declared) = ancestor(node, &["variable_declarator"]).and_then(|declarator| declarator.child_by_field_name("name")) else { return false };
    let scope = ancestor(node, &["method_declaration", "constructor_declaration", "lambda_expression"]).filter(|_| ancestor(node, &["field_declaration"]).is_none());
    let Some(scope) = scope.or_else(|| ancestor(declared, &["class_body", "record_declaration", "enum_body"])) else { return false };
    every_use(context, scope, &variable, declared, |used| drawn(context, used).is_some_and(|call| spreads(context, call)))
}
