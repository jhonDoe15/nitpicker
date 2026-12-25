//! `no-all-or-nothing-batch`: `Promise.all` over file inputs whose callback can fail per input. Ported from
//! `no-all-or-nothing-batch.mts`.
use super::failing::unhandled_failing_call;
use super::inputs::is_independent_inputs;
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::function_values::function_of;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-all-or-nothing-batch";
const MESSAGE: &str = "One input that fails here rejects the whole `Promise.all` and discards the results of every other input. Decide per input: catch the failure inside the callback and return a skipped-input entry or an error result, then fail at the end if the caller needs that, or use `Promise.allSettled`.";

fn is_named_member(callee: Node, owner: &str, name: &str) -> bool {
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee
            .node("object")
            .is_some_and(|object| object.is("Identifier") && name_of(Some(object)).as_deref() == Some(owner))
        && callee
            .node("property")
            .is_some_and(|property| property.is("Identifier") && name_of(Some(property)).as_deref() == Some(name))
}

fn is_collected(node: Node) -> bool {
    let awaited = node
        .parent()
        .filter(|parent| parent.is("AwaitExpression"))
        .unwrap_or(node);
    let Some(parent) = awaited.parent() else { return false };
    match parent.kind() {
        "ReturnStatement" | "VariableDeclarator" | "AssignmentExpression" => true,
        "ArrowFunctionExpression" => parent.node("body") == Some(awaited),
        _ => false,
    }
}

fn map_call(node: Option<Node>) -> Option<Node> {
    let call = node.filter(|call| call.is("CallExpression") && call.list("arguments").len() == 1)?;
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    (name_of(Some(property)).as_deref() == Some("map")).then_some(call)
}

fn is_inside_try(node: Node) -> bool {
    let scope = node
        .ancestors()
        .find(|ancestor| matches!(ancestor.kind(), "FunctionDeclaration" | "FunctionExpression"));
    node.ancestors().any(|ancestor| {
        ancestor.is("TryStatement")
            && ancestor.node("handler").is_some()
            && ancestor.node("block").is_some_and(|block| block.contains(node))
            && scope.is_none_or(|scope| scope.contains(ancestor))
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        if !node
            .node("callee")
            .is_some_and(|callee| is_named_member(callee, "Promise", "all"))
        {
            continue;
        }
        let Some(mapped) = map_call(node.list("arguments").first().copied().flatten()) else {
            continue;
        };
        if !is_collected(node) || is_inside_try(node) {
            continue;
        }
        if !mapped
            .node("callee")
            .and_then(|callee| callee.node("object"))
            .is_some_and(|object| is_independent_inputs(scopes, object))
        {
            continue;
        }
        let callback = mapped
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .and_then(|callback| function_of(scopes, callback));
        if callback.is_some_and(|callback| unhandled_failing_call(callback).is_some()) {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
