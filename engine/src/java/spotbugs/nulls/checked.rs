//! Calls that check a value is not null, written out or added by javac: SpotBugs reports no value that only may be
//! null when such a call starts after the place the value came from (NP_NULL_ON_SOME_PATH, NP_NULL_PARAM_DEREF),
//! while values certainly null are still reported. The calls are `Objects.requireNonNull` and any method whose name
//! starts with `check` or `assert`; javac adds one for `outer.new Inner()` and for a method reference on a value
//! (`field::method`), not on `this`, `super`, a type, a string literal or a value just created. Lambdas and the
//! bodies of anonymous classes are bodies of their own.
use super::super::Context;
use super::paths::strip;
use crate::java::types::expr::Receiver;
use std::collections::HashMap;
use tree_sitter::Node;

pub struct Checks {
    pub starts: Vec<usize>,
    pub nodes: HashMap<usize, usize>,
}

impl Checks {
    pub fn of(context: &Context, body: Node) -> Self {
        let mut checks = Checks {
            starts: Vec::new(),
            nodes: HashMap::new(),
        };
        let mut pending = vec![body];
        while let Some(node) = pending.pop() {
            checks.nodes.insert(node.id(), node.start_byte());
            let found = match node.kind() {
                "lambda_expression" | "class_body" => continue,
                "method_invocation" => checking(context, node),
                "object_creation_expression" => {
                    let outer = node.child(0).filter(|first| first.kind() != "new");
                    outer.is_some_and(|outer| strip(outer).kind() != "this")
                }
                "method_reference" => node.child(0).is_some_and(|on| on_value(context, on)),
                _ => false,
            };
            if found {
                checks.starts.push(node.start_byte());
            }
            pending.extend(crate::engine::source::children(node));
        }
        checks
    }

    /// Whether a check starts after the node a value came from; a value made outside the body counts as made first.
    pub fn after(&self, origin: usize, body: Node) -> bool {
        let from = self.nodes.get(&origin).copied().unwrap_or(body.start_byte());
        self.starts.iter().any(|start| *start > from)
    }
}

fn checking(context: &Context, call: Node) -> bool {
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    if name.starts_with("check") || name.starts_with("assert") {
        return true;
    }
    name == "requireNonNull"
        && context
            .resolver
            .resolve_call(call)
            .is_some_and(|call| call.declaring == "java.util.Objects")
}

fn on_value(context: &Context, on: Node) -> bool {
    let on = strip(on);
    match on.kind() {
        "this" | "super" | "string_literal" | "object_creation_expression" => false,
        _ => !matches!(context.resolver.receiver(on), Some(Receiver::Static(_)) | None),
    }
}
