//! FindSecBugs' deserialization gadget detector, as measured: a serializable class (an enum and a record too) with a
//! method named `readObject` or `readResolve`, or the `invoke` of a serializable `InvocationHandler`, that makes more
//! than three calls.
//! Calls named `readObject` do not count. It is one finding at the class, at priority 2 when such a method calls
//! `Method` or `Constructor` and 3 otherwise.
use super::super::Context;
use super::super::classes::lines::class_first;
use super::calls::owner;
use crate::engine::source::{children, named_children};
use crate::java::helpers::class_body;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "DESERIALIZATION_GADGET";
pub const MARKS: &[&str] = &["readObject", "readResolve", "InvocationHandler"];
const REFLECTIVE: &[&str] = &["java.lang.reflect.Method", "java.lang.reflect.Constructor"];

/// The calls javac writes for the code of one method, and whether one of them is reflective.
#[derive(Default)]
struct Calls {
    count: usize,
    reflective: bool,
}

fn text_of(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(ref kind) if kind.name() == "java.lang.String")
}

fn joins(context: &Context, node: Node) -> bool {
    node.kind() == "binary_expression"
        && context.resolver.constant_string(node).is_none()
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "+")
        && text_of(context, node)
}

fn count<'a>(context: &Context<'a>, own: &str, node: Node<'a>, calls: &mut Calls) {
    match node.kind() {
        "class_body" => return,
        "lambda_expression" => {
            calls.count += 1;
            return;
        }
        "method_reference" => {
            let bound = node.named_child(0).is_some_and(|receiver| {
                !matches!(receiver.kind(), "this" | "super") && context.resolver.type_of(receiver).is_some()
            });
            calls.count += 1 + usize::from(bound);
            return;
        }
        "explicit_constructor_invocation" | "assert_statement" => calls.count += 1,
        "object_creation_expression" => {
            let outer = node.child(0).is_some_and(|first| first.kind() != "new");
            calls.count += 1 + usize::from(outer);
        }
        "assignment_expression"
            if node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "+=")
                && node
                    .child_by_field_name("left")
                    .is_some_and(|left| text_of(context, left)) =>
        {
            calls.count += 1;
        }
        "finally_clause" => {
            for part in children(node) {
                self::count(context, own, part, calls);
            }
        }
        "enhanced_for_statement" => {
            let listed = node
                .child_by_field_name("value")
                .is_some_and(|value| !matches!(context.resolver.type_of(value), Some(Type::Array(_))));
            calls.count += if listed { 3 } else { 0 };
        }
        "binary_expression" if joins(context, node) && !node.parent().is_some_and(|outer| joins(context, outer)) => {
            calls.count += 1;
        }
        "method_invocation" => {
            let named_read = node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "readObject");
            if !named_read {
                calls.count += 1;
                let called = context.resolver.resolve_call(node);
                let written = called.and_then(|call| owner(context, own, node, &call));
                calls.reflective |= written.is_some_and(|class| REFLECTIVE.contains(&class.as_str()));
            }
        }
        _ => {}
    }
    for part in children(node) {
        count(context, own, part, calls);
    }
}

fn is_a(context: &Context, own: &str, listed: &str) -> bool {
    context.resolver.index.is_subtype_seen(own, listed)
}

pub fn check<'a>(context: &Context<'a>, own: &str, class: Node<'a>) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let serializable = class.kind() == "enum_declaration" || is_a(context, own, "java.io.Serializable");
    let Some(body) = class_body(class).filter(|_| serializable) else {
        return;
    };
    let handler = is_a(context, own, "java.lang.reflect.InvocationHandler");
    let members = super::super::place::members(body);
    let gadgets: Vec<Calls> = members
        .iter()
        .filter(|member| member.kind() == "method_declaration")
        .filter_map(|member| {
            let name = context.text(member.child_by_field_name("name")?);
            let entry = matches!(name, "readObject" | "readResolve") || (handler && name == "invoke");
            let body = member.child_by_field_name("body").filter(|_| entry)?;
            let mut calls = Calls::default();
            named_children(body)
                .into_iter()
                .for_each(|statement| count(context, own, statement, &mut calls));
            (calls.count > 3).then_some(calls)
        })
        .collect();
    if gadgets.is_empty() {
        return;
    }
    let priority = if gadgets.iter().any(|calls| calls.reflective) {
        2
    } else {
        3
    };
    let line = class_first(context, own, class, &members).unwrap_or_else(|| context.line(class));
    context.report_listed(
        PATTERN,
        class,
        line,
        "This class could make application using serialization vulnerable".to_string(),
        super::super::place::class(context, own),
        priority,
        Vec::new(),
    );
}
