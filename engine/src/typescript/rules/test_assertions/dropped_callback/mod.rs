//! `no-dropped-test-callback`: a call that returns a plain function and drops it, as a statement or as the body
//! of an arrow function that is expected to return nothing.
mod returned;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::{kind, type_flags};
use std::cell::RefCell;

const RULE: &str = "no-dropped-test-callback";
const CONDITION: &str = "declared-in-tests";
const MESSAGE: &str = "This call returns a function that is dropped, so it never runs and the check inside it never happens. Call it (`check(ctx)()`), pass it on (`run(check(ctx))`) or assign it. An exception fits only a function that returns a callback on purpose.";
const NULLISH_WRAPPERS: &[&str] = &["ChainExpression", "TSNonNullExpression", "TSAsExpression"];

fn dropped_call<'v>(types: &RefCell<Types>, node: Node<'v>) -> Option<Node<'v>> {
    let body = match node.kind() {
        "ExpressionStatement" => node.node("expression")?,
        "ArrowFunctionExpression" if node.flag("expression") => node.node("body")?,
        _ => return None,
    };
    let call = unwrap(body, NULLISH_WRAPPERS);
    if !call.is("CallExpression") {
        return None;
    }
    if node.is("ArrowFunctionExpression") {
        let contextual = types
            .borrow_mut()
            .contextual_type(kind::ARROW_FUNCTION, node.start(), node.end());
        if !returned::returns_void(&mut types.borrow_mut(), contextual) {
            return None;
        }
    }
    Some(call)
}

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let mut found = Vec::new();
    for node in view.nodes() {
        let Some(call) = dropped_call(types, node) else {
            continue;
        };
        let verdict = returned::dropped(&mut types.borrow_mut(), call);
        if types.borrow().refused.is_some() {
            return;
        }
        if let Some(declaration) = verdict {
            found.push((call.start(), call.end(), declaration));
        }
    }
    for (start, end, declaration) in found {
        let conditions = declaration
            .map(|path| vec![(CONDITION.to_string(), path)])
            .unwrap_or_default();
        context.report_when(RULE, start, Some(end), MESSAGE.to_string(), conditions);
    }
}

pub(super) fn is_void(flags: u32) -> bool {
    flags & type_flags::VOID != 0
}
