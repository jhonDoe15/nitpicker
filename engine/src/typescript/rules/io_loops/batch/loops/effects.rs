//! `isInert` and `isAlwaysReached`: a sequential loop does nothing else with effects but the repeated call, and
//! nothing before the call's statement skips it.
use super::{LoopCall, descendants_within};
use crate::typescript::rules::io_loops::batch::Ask;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::view::Node;

impl<'v> Ask<'_, '_, 'v> {
    fn is_quiet(&mut self, node: Node<'v>, target: Node) -> Option<bool> {
        if target.contains(node) {
            return Some(true);
        }
        match node.kind() {
            "AwaitExpression" => Some(target.parent() == Some(node)),
            "YieldExpression" => Some(false),
            "ForOfStatement" => Some(!node.flag("await")),
            "CallExpression" | "TaggedTemplateExpression" => Some(!self.has_effects(node)?),
            _ => Some(true),
        }
    }

    /// `isInert`; `None` when the compiler refused.
    pub fn is_inert(&mut self, found: &LoopCall<'v>, target: Node) -> Option<bool> {
        if !found.sequential {
            return Some(true);
        }
        for node in found.body.descendants() {
            if !self.is_quiet(node, target)? {
                return Some(false);
            }
        }
        Some(true)
    }
}

/// `isAlwaysReached`: no statement before the call's own `continue`s, returns or throws.
pub fn is_always_reached(found: &LoopCall) -> bool {
    if !found.body.is("BlockStatement") {
        return true;
    }
    let before = found
        .body
        .nodes("body")
        .into_iter()
        .take_while(|statement| *statement != found.statement);
    !before.into_iter().any(|statement| {
        descendants_within(statement, is_function)
            .into_iter()
            .any(|node| matches!(node.kind(), "ContinueStatement" | "ReturnStatement" | "ThrowStatement"))
    })
}
