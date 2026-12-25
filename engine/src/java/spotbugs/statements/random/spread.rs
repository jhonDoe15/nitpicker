//! Numbers that only spread load or draw a sample: an index into a list of servers, or a draw compared with a
//! sampling rate. Guessing them gains an attacker nothing.
use super::{Context, stored_in, words};
use crate::engine::source::{ancestor, named_children, parent};
use tree_sitter::Node;

const SERVERS: &[&str] = &[
    "server",
    "servers",
    "node",
    "nodes",
    "host",
    "hosts",
    "instance",
    "instances",
    "endpoint",
    "endpoints",
    "replica",
    "replicas",
    "backend",
    "backends",
    "broker",
    "brokers",
    "peer",
    "peers",
    "upstream",
    "upstreams",
    "shard",
    "shards",
    "partition",
    "partitions",
    "worker",
    "workers",
];
const SAMPLING: &[&str] = &[
    "sample",
    "sampled",
    "sampling",
    "rate",
    "ratio",
    "percent",
    "percentage",
    "probability",
    "chance",
    "fraction",
];

fn names(context: &Context, node: Node, wanted: &[&str]) -> bool {
    let mut found = false;
    crate::engine::source::walk(node, |part| {
        found |= part.kind() == "identifier"
            && words(context.text(part))
                .iter()
                .any(|word| wanted.contains(&word.as_str()));
    });
    found
}

/// Whether the collection's own name, or the getter that hands it out, ends in a server word: `liveServers` and
/// `config.nodes()` do, `serverSecrets` and `hostChars` do not.
fn servers(context: &Context, collection: Node) -> bool {
    let name = match collection.kind() {
        "identifier" => Some(collection),
        "field_access" => collection.child_by_field_name("field"),
        "method_invocation" => collection.child_by_field_name("name"),
        _ => None,
    };
    name.is_some_and(|name| {
        words(context.text(name))
            .last()
            .is_some_and(|word| SERVERS.contains(&word.as_str()))
    })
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
                    return ["left", "right"]
                        .iter()
                        .filter_map(|side| holder.child_by_field_name(side))
                        .any(|side| side.id() != value.id() && names(context, side, SAMPLING));
                }
                value = holder;
            }
            "array_access" => {
                return holder
                    .child_by_field_name("index")
                    .is_some_and(|index| index.id() == value.id())
                    && holder
                        .child_by_field_name("array")
                        .is_some_and(|array| servers(context, array));
            }
            "argument_list" => {
                let Some(call) = parent(holder) else { return false };
                let method = call.child_by_field_name("name").map(|name| context.text(name));
                if matches!(method, Some("abs" | "floorMod")) {
                    value = call;
                    continue;
                }
                let single = method == Some("get") && named_children(holder).len() == 1;
                return single
                    && call
                        .child_by_field_name("object")
                        .is_some_and(|object| servers(context, object));
            }
            "variable_declarator" => {
                let Some(name) = holder.child_by_field_name("name") else {
                    return false;
                };
                let Some(body) = ancestor(
                    holder,
                    &["method_declaration", "constructor_declaration", "lambda_expression"],
                ) else {
                    return false;
                };
                return every_use(context, body, context.text(name), name, |used| spreads(context, used));
            }
            _ => return false,
        }
    }
    false
}

/// Whether the variable is used at least once, and every use passes the test.
fn every_use<'a>(
    context: &Context,
    scope: Node<'a>,
    variable: &str,
    declared: Node<'a>,
    test: impl Fn(Node<'a>) -> bool,
) -> bool {
    let mut uses = Vec::new();
    crate::engine::source::walk(scope, |part| {
        let written = parent(part).is_some_and(|holder| {
            let target = match holder.kind() {
                "variable_declarator" => holder.child_by_field_name("name"),
                "assignment_expression" => holder.child_by_field_name("left"),
                "field_access" => parent(holder)
                    .filter(|assigned| {
                        assigned.kind() == "assignment_expression"
                            && assigned.child_by_field_name("left") == Some(holder)
                    })
                    .and(Some(part)),
                _ => None,
            };
            target == Some(part)
        });
        let called = parent(part).is_some_and(|holder| {
            holder.kind() == "method_invocation" && holder.child_by_field_name("name") == Some(part)
        });
        if part.kind() == "identifier"
            && context.text(part) == variable
            && part.id() != declared.id()
            && !written
            && !called
        {
            uses.push(part);
        }
    });
    !uses.is_empty() && uses.into_iter().all(test)
}

/// The number a `next..` call draws from the generator, when the node is its receiver.
fn drawn<'a>(context: &Context, generator: Node<'a>) -> Option<Node<'a>> {
    let mut receiver = generator;
    if parent(receiver)
        .is_some_and(|holder| holder.kind() == "field_access" && holder.child_by_field_name("field") == Some(receiver))
    {
        receiver = parent(receiver)?;
    }
    let call = parent(receiver)
        .filter(|call| call.kind() == "method_invocation" && call.child_by_field_name("object") == Some(receiver))?;
    call.child_by_field_name("name")
        .is_some_and(|name| context.text(name).starts_with("next"))
        .then_some(call)
}

/// The body of the class that holds every other class around the node.
fn outermost(node: Node) -> Option<Node> {
    let mut found = None;
    let mut at = parent(node);
    while let Some(holder) = at {
        if matches!(holder.kind(), "class_body" | "record_declaration" | "enum_body") {
            found = Some(holder);
        }
        at = parent(holder);
    }
    found
}

/// The declarator of the field of the name in a class around the node.
fn field_named<'a>(context: &Context, node: Node<'a>, name: &str) -> Option<Node<'a>> {
    let mut found = None;
    crate::engine::source::walk(outermost(node)?, |part| {
        let named = part.kind() == "variable_declarator"
            && part
                .child_by_field_name("name")
                .is_some_and(|written| context.text(written) == name);
        if named && parent(part).is_some_and(|holder| holder.kind() == "field_declaration") {
            found = Some(part);
        }
    });
    found
}

/// Whether every number drawn from the generator spreads load or samples. A field other files can read is not
/// judged: its other uses are unseen.
pub fn only_spreads_load(context: &Context, node: Node) -> bool {
    if node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "random")
    {
        return spreads(context, node);
    }
    if let Some(call) = drawn(context, node) {
        return spreads(context, call);
    }
    let Some(variable) = stored_in(context, node) else {
        return false;
    };
    let local = ancestor(node, &["variable_declarator"]).filter(|_| ancestor(node, &["field_declaration"]).is_none());
    let Some(declarator) = local.or_else(|| field_named(context, node, &variable)) else {
        return false;
    };
    let Some(declared) = declarator.child_by_field_name("name") else {
        return false;
    };
    let scope = match parent(declarator).filter(|holder| holder.kind() == "field_declaration") {
        Some(field) => {
            let hidden = named_children(field)
                .into_iter()
                .any(|part| part.kind() == "modifiers" && context.text(part).contains("private"));
            outermost(field).filter(|_| hidden)
        }
        None => ancestor(
            node,
            &["method_declaration", "constructor_declaration", "lambda_expression"],
        ),
    };
    let Some(scope) = scope else { return false };
    every_use(context, scope, &variable, declared, |used| {
        drawn(context, used).is_some_and(|call| spreads(context, call))
    })
}
