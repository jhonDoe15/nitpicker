//! InfiniteRecursiveLoop, measured on test code:
//! - IL_INFINITE_RECURSIVE_LOOP, priority 1: a method, not private, that calls itself on `this` (or a static one) where
//!   nothing can end it. Either every way through the method that does not throw reaches the call, or the call hands on
//!   the parameters as they came and the code before it calls nothing and stores into no field or array, so the same
//!   tests come out the same way again; not when a `long` or `double` parameter has another after it. Once per line.
//! - IL_CONTAINER_ADDED_TO_ITSELF, priority 2: `c.add(c)` on a local, for a `boolean add(Object)`. Once per line.
use super::super::super::dumb::numbers::source::{Source, source};
use super::super::super::dumb::numbers::values::local_value;
use super::super::super::fields::field_key;
use super::super::super::idioms::called;
use super::super::super::place;
use super::super::{Method, Single, side};
use super::jumps::{inside, is_loop};
use crate::engine::source::{named_children, parent};
use crate::java::helpers::{arguments, has_modifier};
use crate::java::spotbugs::Context;
use crate::java::types::expr::unwrap;
use crate::java::types::model::{OBJECT, Type};
use tree_sitter::Node;

pub const RECURSION: &str = "IL_INFINITE_RECURSIVE_LOOP";
pub const ITSELF: &str = "IL_CONTAINER_ADDED_TO_ITSELF";

fn parameters<'c>(context: &'c Context, member: Node) -> Vec<&'c str> {
    member
        .child_by_field_name("parameters")
        .map_or_default(named_children)
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .filter_map(|part| {
            part.child_by_field_name("name").or_else(|| {
                named_children(part)
                    .into_iter()
                    .find(|inner| inner.kind() == "variable_declarator")
                    .and_then(|inner| inner.child_by_field_name("name"))
            })
        })
        .map(|name| context.text(name))
        .collect()
}

/// Whether a call names the method it is written in, on the same object.
fn calls_itself(method: &Method, call: Node) -> Option<bool> {
    let (context, member) = (method.context, method.member);
    let name = member.child_by_field_name("name")?;
    if context.text(call.child_by_field_name("name")?) != context.text(name) {
        return Some(false);
    }
    let fixed = has_modifier(member, "static");
    if let Some(object) = call.child_by_field_name("object").map(unwrap)
        && object.kind() != "this"
        && !fixed
    {
        let held = local_value(context, object).map(unwrap)?;
        if held.kind() != "this" {
            return Some(false);
        }
    }
    let resolved = context.resolver.resolve_call(call)?;
    let shown = called(context, &resolved.declaring, &resolved.method.name, &resolved.method.parameters);
    Some(resolved.declaring == method.own && shown == method.label)
}

fn returns(node: Node) -> bool {
    let mut found = false;
    inside(node, &mut |part| {
        found |= part.kind() == "return_statement";
        !found
    });
    found
}

/// Whether every way through the method that does not throw comes to the call.
fn always(member: Node, call: Node) -> bool {
    let mut below = call;
    while let Some(at) = parent(below).filter(|at| *at != member) {
        let part = |name| at.child_by_field_name(name) == Some(below);
        let reached = match at.kind() {
            "if_statement" | "ternary_expression" | "switch_expression" | "switch_statement" => part("condition"),
            "while_statement" => part("condition"),
            "for_statement" => part("init") || part("condition"),
            "enhanced_for_statement" => part("value"),
            "try_statement" | "try_with_resources_statement" => !part_of(at, below, "catch_clause"),
            "binary_expression" => {
                part("left")
                    || !matches!(
                        at.child_by_field_name("operator").map(|operator| operator.kind()),
                        Some("&&" | "||")
                    )
            }
            "assert_statement" | "lambda_expression" | "class_body" | "switch_rule" => false,
            "do_statement" => part("body") && !jumps(at),
            "labeled_statement" => !jumps(at),
            _ => true,
        };
        let before = named_children(at)
            .into_iter()
            .take_while(|other| *other != below)
            .any(returns);
        if !reached || before {
            return false;
        }
        below = at;
    }
    true
}

fn part_of(at: Node, below: Node, kind: &str) -> bool {
    named_children(at)
        .into_iter()
        .any(|part| part == below && part.kind() == kind)
}

fn jumps(node: Node) -> bool {
    let mut found = false;
    inside(node, &mut |part| {
        found |= matches!(part.kind(), "break_statement" | "continue_statement");
        !found
    });
    found
}

/// Whether the call hands on the parameters as they came, with nothing done before it that could change a test.
fn repeats<'a>(method: &Method<'_, 'a>, call: Node<'a>) -> bool {
    let context = method.context;
    let names = parameters(context, method.member);
    let given = arguments(call);
    let same = given.len() == names.len()
        && given
            .iter()
            .zip(&names)
            .all(|(value, name)| matches!(source(context, *value, 0), Source::Local(held) if held == *name));
    let mut looped = None;
    let mut at = parent(call);
    while let Some(node) = at.filter(|node| *node != method.member) {
        if is_loop(node) {
            looped = Some(node);
        }
        at = parent(node);
    }
    let end = looped.map_or(call.start_byte(), |node| node.end_byte());
    let changed = method
        .stores
        .iter()
        .any(|(at, name)| at.start_byte() < end && names.contains(name));
    let acts = method.nodes.iter().any(|node| {
        node.end_byte() <= call.end_byte()
            && *node != call
            && match node.kind() {
                "method_invocation" | "object_creation_expression" => true,
                "assignment_expression" => side(*node, "left").is_some_and(|target| kept(context, target)),
                "update_expression" => named_children(*node)
                    .into_iter()
                    .any(|target| kept(context, unwrap(target))),
                _ => false,
            }
            || node.kind() == "enhanced_for_statement"
                && node.start_byte() < call.start_byte()
                && side(*node, "value")
                    .is_none_or(|value| !matches!(context.resolver.type_of(value), Some(Type::Array(_))))
    });
    same && !changed && !acts && !shifted(context, method.member)
}

/// Whether a parameter that takes two places in the frame comes before another one.
fn shifted(context: &Context, member: Node) -> bool {
    let listed: Vec<Node> = member
        .child_by_field_name("parameters")
        .map_or_default(named_children)
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .collect();
    listed.iter().rev().skip(1).any(|part| {
        part.child_by_field_name("type")
            .is_some_and(|kind| matches!(context.text(kind), "long" | "double"))
            && part.child_by_field_name("dimensions").is_none()
    })
}

fn kept(context: &Context, target: Node) -> bool {
    target.kind() == "array_access" || field_key(context, target).is_some()
}

pub fn recursion<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    if node.kind() != "method_invocation"
        || method.lambda
        || method.member.kind() != "method_declaration"
        || has_modifier(method.member, "private")
        || !calls_itself(method, node)?
        || !(always(method.member, node) || repeats(method, node))
    {
        return None;
    }
    let label = method.label;
    Some(Single {
        pattern: RECURSION,
        line: method.called(node),
        node,
        priority: 1,
        message: format!("There is an apparent infinite recursive loop in {label}"),
        place: place::function(label),
        arguments: vec![label.to_string()],
    })
}

pub fn itself<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    let named = node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "add");
    let [given] = arguments(node)[..] else { return None };
    let object = named.then(|| side(node, "object")).flatten()?;
    let (Source::Local(container), Source::Local(added)) = (source(context, object, 0), source(context, given, 0))
    else {
        return None;
    };
    let call = (container == added).then(|| context.resolver.resolve_call(node)).flatten()?;
    let takes = matches!(&call.method.parameters[..], [only] if only.name() == OBJECT)
        && call.method.returns == Type::Primitive("boolean")
        && !call.method.is_static;
    takes.then(|| Single {
        pattern: ITSELF,
        line: method.called(node),
        node,
        priority: 2,
        message: format!("A collection is added to itself in {label}"),
        place: place::function(label),
        arguments: vec![label.to_string()],
    })
}
