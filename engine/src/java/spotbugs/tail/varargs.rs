//! VarArgsProblems, from SpotBugs 4.9.8 lab rows. javac packs a single
//! primitive array into a one-element T[] for generic varargs. Passing it
//! to plain Object... instead creates Object[], which did not trigger.
use super::super::catches::slots::Slots;
use super::super::idioms::{Compiled, called};
use super::super::taint::lines;
use super::super::{Context, place};
use crate::engine::source::named_children;
use crate::java::javac::locals::{Found, Scopes, declaration};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const RULE: &str = "VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG";

fn elements(node: Node) -> Vec<Node> {
    named_children(node).into_iter().filter(|n| !n.kind().ends_with("comment")).collect()
}

fn candidate<'a>(context: &Context, call: Node<'a>) -> Option<(Node<'a>, String, String, u8)> {
    let args = elements(call.child_by_field_name("arguments")?);
    let last = unwrap(*args.last()?);
    let explicit = last.kind() == "array_creation_expression";
    let local = if explicit {
        let values = elements(last.child_by_field_name("value")?);
        let [value] = values.as_slice() else { return None };
        unwrap(*value)
    } else {
        last
    };
    if local.kind() != "identifier" {
        return None;
    }
    let Type::Array(element) = context.resolver.type_of(local)? else { return None };
    let Type::Primitive(kind) = *element else { return None };
    if kind == "boolean" {
        return None;
    }
    let found = context.resolver.resolve_call(call)?;
    let method = &found.method;
    if args.len() != method.parameters.len() || method.parameters.last()?.name() != "java.lang.Object[]" {
        return None;
    }
    if explicit {
        if context.resolver.type_of(last)?.name() != format!("{kind}[][]") {
            return None;
        }
    } else {
        let Type::Array(component) = method.generic_parameters.last()? else { return None };
        if !method.varargs || !matches!(component.as_ref(), Type::Variable(_)) {
            return None;
        }
        if call.child_by_field_name("type_arguments").is_some_and(|types| !context.text(types).contains("[]")) {
            return None;
        }
    }
    let priority = if found.declaring == "java.util.Arrays" && method.name == "asList" { 1 } else { 2 };
    let target = called(context, &found.declaring, &method.name, &method.parameters);
    Some((local, format!("{kind}[]"), target, priority))
}

pub fn check(context: &Context, methods: &[Compiled]) {
    if !context.wants(&[RULE]) {
        return;
    }
    for method in methods {
        let mut locals = None;
        let mut reported = std::collections::HashSet::new();
        for &call in &method.nodes {
            if call.kind() != "method_invocation" {
                continue;
            }
            let Some((local, kind, target, priority)) = candidate(context, call) else { continue };
            let (scopes, slots) = locals.get_or_insert_with(|| (Scopes::of(context.file, method.member), Slots::of(context, call)));
            let Some(Found::Local(declared)) = declaration(context.resolver, scopes, local, context.text(local)) else { continue };
            // The same load in slots 0, 1, 2 or 4 reports. Slot 3 is silent.
            if slots.slot(declared) == Some(3) {
                continue;
            }
            let line = lines::line(context, call);
            if !reported.insert((line, target.clone(), kind.clone())) {
                continue;
            }
            let label = &method.label;
            let message = format!("{kind} passed to varargs method {target} in {label}");
            context.report_listed(RULE, call, line, message, place::function(label), priority, vec![kind, target, label.clone()]);
        }
    }
}
