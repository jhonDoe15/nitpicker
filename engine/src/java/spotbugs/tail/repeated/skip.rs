use super::super::super::Context;
use crate::engine::source::named_children;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use tree_sitter::Node;

fn counter(context: &Context, inner: Node) -> bool {
    let target = match inner.kind() {
        "update_expression" => inner.named_child(0),
        "assignment_expression" => {
            let step = inner
                .child_by_field_name("operator")
                .is_some_and(|op| matches!(op.kind(), "+=" | "-="));
            let small = inner
                .child_by_field_name("right")
                .is_some_and(|value| value.kind() == "decimal_integer_literal" && context.text(value).len() <= 4);
            if step && small {
                inner.child_by_field_name("left")
            } else {
                None
            }
        }
        _ => None,
    };
    target
        .filter(|target| target.kind() == "identifier")
        .is_some_and(|target| {
            matches!(
                context.resolver.binding(target, context.text(target)),
                Some(Binding::Local(Some(Type::Primitive("int"))))
            )
        })
}

fn update(context: &Context, guard: Node) -> bool {
    guard.kind() == "for_statement"
        && guard
            .child_by_field_name("update")
            .is_some_and(|step| counter(context, step))
}

pub fn skipped_body(context: &Context, guard: Node) -> bool {
    let looping = guard.kind() != "if_statement";
    let field = if looping { "body" } else { "consequence" };
    let Some(mut body) = guard.child_by_field_name(field) else {
        return false;
    };
    while body.kind() == "block" {
        let Some(first) = named_children(body)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
        else {
            return !looping || update(context, guard);
        };
        body = first;
    }
    match body.kind() {
        "return_statement" => body.named_child_count() == 0,
        "break_statement" => true,
        ";" => !looping || update(context, guard),
        "expression_statement" => {
            body.named_child(0).is_some_and(|inner| counter(context, inner))
                || body.named_child(0).is_some_and(|call| {
                    call.kind() == "method_invocation"
                        && call
                            .child_by_field_name("arguments")
                            .is_some_and(|args| args.named_child_count() == 0)
                        && context
                            .resolver
                            .resolve_call(call)
                            .is_some_and(|found| found.method.is_static)
                })
        }
        _ => false,
    }
}
