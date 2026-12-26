//! WrongOneof: a getter of another field of a proto `oneof`, inside the switch case of one of its fields.
use super::Context;
use super::already_pure::{Ce, Constants};
use super::nodes::{position, unparenthesized};
use super::positions::receiver;
use super::reach::{can_fall_through, cases, is_default};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, walk};
use crate::java::types::model::{Type, flag};
use std::collections::HashSet;
use tree_sitter::Node;

const ONE_OF_ENUM: &str = "com.google.protobuf.AbstractMessageLite.InternalOneOfEnum";

/// `"get" + UPPER_UNDERSCORE.to(UPPER_CAMEL, name)`.
fn getter(name: &str) -> String {
    let mut out = String::from("get");
    for word in name.split('_') {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars.map(|value| value.to_ascii_lowercase()));
        }
    }
    out
}

fn case_names(context: &Context, case: Node<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for label in children(case).into_iter().filter(|part| part.kind() == "switch_label") {
        for part in named_children(label) {
            let name = match part.kind() {
                "identifier" => context.text(part),
                "field_access" => part
                    .child_by_field_name("field")
                    .map_or("", |field| context.text(field)),
                _ => continue,
            };
            names.push(getter(name));
        }
    }
    names
}

pub fn wrong_oneof(context: &Context, node: Node) {
    if node.tag() != "switch_expression" {
        return;
    }
    let condition = node.child_by_field_name("condition");
    let Some(selector) = condition.and_then(|condition| condition.named_child(0)) else {
        return;
    };
    let Some(Type::Class(name, _)) = context.resolver.type_of(selector) else {
        return;
    };
    let call = unparenthesized(selector);
    if !context.resolver.index.is_subtype(&name, ONE_OF_ENUM) || call.kind() != "method_invocation" {
        return;
    }
    let Some(target) = receiver(call) else { return };
    let constants = Constants::new(context);
    let Some(chain) = constants.expression(target) else {
        return;
    };
    let Some(info) = context.resolver.index.get(&name) else {
        return;
    };
    let getters: HashSet<String> = info
        .fields
        .iter()
        .filter(|field| field.flags & flag::ENUM != 0)
        .map(|field| getter(&field.name))
        .collect();
    let mut allowed: HashSet<String> = HashSet::new();
    for case in cases(node) {
        if is_default(context, case) {
            break;
        }
        allowed.extend(case_names(context, case));
        walk(case, |inner| {
            let is_wrong = |method: &str| getters.contains(method) && !allowed.contains(method);
            let Some(method) = called_on(context, &constants, inner, &chain).filter(|method| is_wrong(method)) else {
                return;
            };
            let message = format!(
                "{method} is guaranteed to return the default instance, given this is within a switch over a one_of."
            );
            context.report_fixed("WrongOneof", inner, position(inner), &message, &[]);
        });
        if !can_fall_through(context, case) {
            allowed.clear();
        }
    }
}

/// The name of the method a call calls on the value the chain reads.
fn called_on<'c, 'a: 't, 't>(
    context: &'c Context<'a>,
    constants: &Constants<'_, 'a, 't>,
    call: Node<'t>,
    chain: &Ce,
) -> Option<&'c str> {
    let target = Some(call)
        .filter(|call| call.kind() == "method_invocation")
        .and_then(receiver)?;
    let is_same = constants.expression(target).is_some_and(|found| found.key == chain.key);
    let name = call.child_by_field_name("name").filter(|_| is_same)?;
    Some(context.text(name))
}
