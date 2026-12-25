//! RectIntersectReturnValueIgnored: a dropped result of `android.graphics.Rect.intersect`, which says whether the two
//! rectangles overlap and leaves the receiver alone when they do not. Error Prone 2.50.0 reports a dropped call only in
//! a compile for Android; a method reference to it where a function without a result is expected is reported in a plain
//! run too (only the call path asks `isAndroidCompatible`), and the message is the same for both.
use super::Context;
use super::call_match::instance_on_exact_class;
use super::positions::preferred;
use super::unused::{dropped, exception_testing, function_returns_void, mocking, throwing_type};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::children;
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;
use tree_sitter::Node;

const MESSAGE: &str = "Return value of android.graphics.Rect.intersect() must be checked";
const RECT: &str = "android.graphics.Rect";

fn call(context: &Context, node: Node) {
    if !context.resolver.index.android_compatible || !instance_on_exact_class(context, node, RECT, &["intersect"]) {
        return;
    }
    let Some(place) = dropped(node) else { return };
    if place.id() != node.id() && function_returns_void(context, place) != Some(true) {
        return;
    }
    if mocking(context, node) || exception_testing(context, node) {
        return;
    }
    context.report(
        "RectIntersectReturnValueIgnored",
        node,
        preferred(context, node),
        MESSAGE,
    );
}

fn reference(context: &Context, node: Node) {
    let parts = children(node);
    let (Some(qualifier), Some(last)) = (parts.first().copied(), parts.last().copied()) else {
        return;
    };
    if context.text(last) != "intersect" {
        return;
    }
    let owner = match context.resolver.receiver(qualifier) {
        Some(Receiver::Value(kind)) => kind.name(),
        Some(Receiver::Static(name)) => name,
        None => match context.resolver.type_node(qualifier) {
            Some(kind) => kind.erased().name(),
            None => return,
        },
    };
    if owner != RECT {
        return;
    }
    let Some(target) = context.resolver.type_of(node) else {
        return;
    };
    let Some((_, function)) = context.resolver.index.functional_method(&target.name()) else {
        return;
    };
    if function.returns != Type::Primitive("void") || throwing_type(context, &target.name()) {
        return;
    }
    context.report("RectIntersectReturnValueIgnored", node, node.start_byte(), MESSAGE);
}

pub fn rect_intersect_return_value_ignored(context: &Context, node: Node) {
    match node.tag() {
        "method_invocation" => call(context, node),
        "method_reference" => reference(context, node),
        _ => {}
    }
}
