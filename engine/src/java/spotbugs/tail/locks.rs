use super::super::idioms::Compiled;
use super::super::{Context, fields, place};
use crate::engine::source::{named_children, parent};
use crate::java::types::expr::unwrap;
use crate::java::types::model::flag;
use tree_sitter::Node;

pub const RULE: &str = "WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL";

fn locks_class(context: &Context, node: Node) -> bool {
    if node.kind() != "synchronized_statement" {
        return false;
    }
    let Some(lock) = named_children(node)
        .into_iter()
        .find(|n| n.kind() == "parenthesized_expression")
    else {
        return false;
    };
    let call = unwrap(lock);
    call.kind() == "method_invocation"
        && call
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "getClass")
        && call.child_by_field_name("object").is_none_or(|object| receiver(object))
}

fn receiver(mut object: Node) -> bool {
    loop {
        object = unwrap(object);
        if object.kind() != "cast_expression" {
            return object.kind() == "this";
        }
        let Some(inner) = object.child_by_field_name("value") else {
            return false;
        };
        object = inner;
    }
}

fn own_static(context: &Context, own: &str, node: Node) -> bool {
    if node.kind() == "identifier" && parent(node).is_some_and(|up| up.child_by_field_name("field") == Some(node)) {
        return false;
    }
    let Some((class, name)) = fields::field_key(context, node) else {
        return false;
    };
    class == own
        && context.resolver.index.field(own, &name).is_some_and(|(_, field)| {
            let inlined = field.flags & flag::FINAL != 0 && field.strict && field.folded.is_some();
            field.flags & flag::STATIC != 0 && !inlined
        })
}

pub fn check(context: &Context, own: &str, methods: &[Compiled]) {
    let index = context.resolver.index;
    let Some(info) = index.get(own).filter(|_| context.wants(&[RULE])) else {
        return;
    };
    let sealed = info.flags & (flag::FINAL | flag::RECORD) != 0;
    let mut subclass = None;
    let mut extended = |context: &Context| {
        *subclass.get_or_insert_with(|| {
            context
                .project
                .sources
                .keys()
                .any(|class| class != own && index.is_subtype(class, own))
        })
    };
    if sealed || (info.flags & flag::ENUM != 0 && !extended(context)) {
        return;
    }
    for method in methods {
        let mut reported = None;
        for (i, &lock) in method.nodes.iter().enumerate() {
            if !locks_class(context, lock) {
                continue;
            }
            let extended = extended(context);
            let shared = method.nodes[i + 1..]
                .iter()
                .take_while(|node| node.start_byte() < lock.end_byte())
                .any(|&node| own_static(context, own, node));
            let priority = 3 - u8::from(extended) - u8::from(shared);
            let line = context.line(lock);
            if priority <= 2 && reported != Some(line) {
                reported = Some(line);
                let label = &method.label;
                let message = format!("Synchronization on getClass rather than class literal in {label}");
                context.report_listed(
                    RULE,
                    lock,
                    line,
                    message,
                    place::function(label),
                    priority,
                    vec![label.clone()],
                );
            }
        }
    }
}
