//! Patterns that follow the code of one compiled method in the order it runs: DMI_RANDOM_USED_ONLY_ONCE (of
//! DumbMethods) and IC_SUPERCLASS_USES_SUBCLASS_DURING_INITIALIZATION (of FindPuzzlers, see `initialization`).
//! Measured for DMI_RANDOM_USED_ONLY_ONCE: once a method has run `new java.util.Random(...)` or
//! `new java.security.SecureRandom(...)` (the constructor itself, not a subclass), every later call that javac writes
//! against one of those two classes is reported, whatever object it is made on, until the method runs any other
//! constructor or a `super.` call (another `invokespecial`); methods of `Object` and the stream methods `ints`,
//! `longs` and `doubles` do not count. One finding per method and called method, at its first call
//! in code order, priority 1. The SARIF place is the called method.
mod initialization;

use super::idioms::{Compiled, called, compiled};
use super::{Context, names};
use crate::engine::source::{ancestor, children, parent};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use crate::java::types::scope::{TYPE_DECLARATIONS, enclosing_types};
use std::collections::HashSet;
use tree_sitter::Node;

pub const RANDOM_ONCE: &str = "DMI_RANDOM_USED_ONLY_ONCE";
pub use initialization::PATTERN as SUBCLASS_IN_INIT;

const GENERATORS: &[&str] = &["java.util.Random", "java.security.SecureRandom"];
const SKIPPED: &[&str] = &[
    "toString",
    "hashCode",
    "equals",
    "getClass",
    "wait",
    "notify",
    "notifyAll",
    "clone",
    "finalize",
    "ints",
    "longs",
    "doubles",
];

/// Where a node's instruction runs in its method: after its operands, and a `for` loop's update after its body.
pub fn runs_at(node: Node) -> (usize, usize) {
    let mut current = node;
    while let Some(above) = parent(current) {
        let mut cursor = above.walk();
        let update = above.kind() == "for_statement"
            && above
                .children_by_field_name("update", &mut cursor)
                .any(|update| update.id() == current.id());
        if update {
            let body = above
                .child_by_field_name("body")
                .map_or(above.end_byte(), |body| body.end_byte());
            return (body, node.end_byte());
        }
        if matches!(
            above.kind(),
            "lambda_expression" | "class_body" | "method_declaration" | "constructor_declaration"
        ) {
            break;
        }
        current = above;
    }
    (node.end_byte(), 0)
}

/// The member of a class body that holds a node: javac runs `super(...)` or `this(...)`, then field initializers,
/// then the rest of a constructor's code.
fn member_of(node: Node) -> Option<Node> {
    let mut current = node;
    loop {
        let above = parent(current)?;
        if matches!(
            above.kind(),
            "class_body" | "enum_body" | "enum_body_declarations" | "interface_body"
        ) {
            return Some(current);
        }
        current = above;
    }
}

fn creates_generator(context: &Context, node: Node) -> bool {
    if node.kind() != "object_creation_expression" || children(node).iter().any(|part| part.kind() == "class_body") {
        return false;
    }
    let made = node
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written));
    made.is_some_and(|made| GENERATORS.contains(&made.erased().name().as_str()))
}

/// The class javac writes into a call: the declared type of the receiver, the class itself without one.
fn written_owner(context: &Context, call: Node) -> Option<String> {
    let object = call.child_by_field_name("object")?;
    if matches!(object.kind(), "this" | "super") {
        return None;
    }
    match context.resolver.type_of(object)?.erased() {
        Type::Class(class, _) => Some(class),
        _ => None,
    }
}

/// The generator class a receiver is known to be: what a `new` right there makes, through casts and parentheses.
fn made_here(context: &Context, object: Node) -> Option<String> {
    let mut current = object;
    while matches!(current.kind(), "parenthesized_expression" | "cast_expression") {
        current = if current.kind() == "cast_expression" {
            current.child_by_field_name("value")?
        } else {
            current.named_child(0)?
        };
    }
    if !creates_generator(context, current) {
        return None;
    }
    current
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written))
        .map(|made| made.erased().name())
}

/// The generator class a local written as one class holds: its one `new` initializer, when nothing else stores into
/// it. SpotBugs names the stored type, not the written one: `Random r = new SecureRandom()` calls `SecureRandom`.
fn stored_in_local(context: &Context, object: Node) -> Option<String> {
    if object.kind() != "identifier"
        || !matches!(
            context.resolver.binding(object, context.text(object)),
            Some(Binding::Local(_))
        )
    {
        return None;
    }
    let name = context.text(object);
    let body = ancestor(
        object,
        &[
            "method_declaration",
            "constructor_declaration",
            "lambda_expression",
            "static_initializer",
            "initializer_block",
        ],
    )?;
    let (mut made, mut stores) = (None, 0);
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        let named = |field: &str| {
            node.child_by_field_name(field)
                .is_some_and(|part| part.kind() == "identifier" && context.text(part) == name)
        };
        match node.kind() {
            "variable_declarator" if named("name") => {
                stores += 1;
                made = node
                    .child_by_field_name("value")
                    .and_then(|value| made_here(context, value));
            }
            "assignment_expression" | "update_expression" if named("left") => stores += 1,
            _ => {}
        }
        pending.extend(children(node));
    }
    made.filter(|_| stores == 1)
}

fn generator_call(context: &Context, node: Node) -> Option<String> {
    if node.kind() != "method_invocation" {
        return None;
    }
    let name = context.text(node.child_by_field_name("name")?);
    if SKIPPED.contains(&name) {
        return None;
    }
    let owner = written_owner(context, node).filter(|owner| GENERATORS.contains(&owner.as_str()))?;
    let call = context.resolver.resolve_call(node)?;
    let owner = node
        .child_by_field_name("object")
        .and_then(|object| made_here(context, object).or_else(|| stored_in_local(context, object)))
        .unwrap_or(owner);
    (!call.method.is_static).then(|| called(context, &owner, name, &call.method.parameters))
}

fn random_once(context: &Context, methods: &[Compiled]) {
    for method in methods {
        if !method.nodes.iter().any(|node| creates_generator(context, *node)) {
            continue;
        }
        let mut created = false;
        let mut seen = HashSet::new();
        for node in calls_in_order(method) {
            if creates_generator(context, node) {
                created = true;
                continue;
            }
            let special = node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "super");
            if special || node.kind() != "method_invocation" {
                created = false;
                continue;
            }
            if let Some(target) = generator_call(context, node).filter(|_| created)
                && seen.insert(target.clone())
            {
                report_once(context, node, (&target, &method.label));
            }
        }
    }
}

/// The calls and creations of a method in the order they run: a `super(...)` or `this(...)` call first, then
/// member after member.
fn calls_in_order<'a>(method: &Compiled<'a>) -> Vec<Node<'a>> {
    let mut parts: Vec<usize> = Vec::new();
    for node in &method.nodes {
        let root = member_of(*node).map_or(0, |root| root.id());
        if !parts.contains(&root) {
            parts.push(root);
        }
    }
    let part_of = |node: Node| {
        let is_first = node.kind() == "explicit_constructor_invocation"
            || ancestor(node, &["explicit_constructor_invocation"]).is_some();
        let root = member_of(node).map_or(0, |root| root.id());
        let part = parts.iter().position(|seen| *seen == root);
        part.filter(|_| !is_first).map(|part| part + 1).unwrap_or_default()
    };
    let mut events: Vec<Node> = method.nodes.clone();
    events.retain(|node| {
        matches!(
            node.kind(),
            "object_creation_expression" | "method_invocation" | "explicit_constructor_invocation"
        )
    });
    events.sort_by_cached_key(|node| (part_of(*node), runs_at(*node)));
    events
}

fn report_once(context: &Context, node: Node, (target, label): (&str, &str)) {
    let line = node
        .child_by_field_name("arguments")
        .map_or_else(|| context.line(node), |arguments| context.line(arguments));
    let class = enclosing_types(context.resolver.scope, node).into_iter().next();
    let shown = class.as_deref().map_or_default(|class| names::binary(context, class));
    let package = names::package_of(&shown);
    context.report_listed(
        RANDOM_ONCE,
        node,
        line,
        format!("Random object created and used only once in {label}"),
        format!("function:{target}|{package}@{shown}"),
        1,
        vec![label.to_string()],
    );
}

pub fn sequence<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(&[RANDOM_ONCE, SUBCLASS_IN_INIT]) {
        return;
    }
    let body = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"));
    if !(TYPE_DECLARATIONS.contains(&class.kind()) || body.is_some()) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
        return;
    };
    let methods = compiled(context, &own, class);
    if context.wants(&[RANDOM_ONCE]) {
        random_once(context, &methods);
    }
    if context.wants(&[SUBCLASS_IN_INIT]) && TYPE_DECLARATIONS.contains(&class.kind()) {
        initialization::check(context, &own, &methods);
    }
}
