//! `frame-loops.mts`: a function declared in the effect that schedules itself with `requestAnimationFrame` on every
//! run and never stops, started by the effect, with no `cancelAnimationFrame` anywhere in the effect.
use super::global_name;
use crate::typescript::rules::react::effects::argument;
use crate::typescript::rules::react::{const_function_of, own_nodes};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use regex::Regex;
use std::sync::LazyLock;

const REQUEST: &str = "requestAnimationFrame";
const EXITS: [&str; 2] = ["ReturnStatement", "ThrowStatement"];

static CANCEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)cancelAnimationFrame(?-u:\b)").expect("pattern"));

fn requested_callback(scopes: &Scopes, node: Node) -> Option<SymbolId> {
    let callee = node.node("callee").filter(|_| node.is("CallExpression"))?;
    if global_name(scopes, callee).as_deref() != Some(REQUEST) {
        return None;
    }
    argument(node, 0)
        .filter(|callback| callback.is("Identifier"))
        .and_then(|callback| variable_of(scopes, callback))
}

fn started_function(scopes: &Scopes, node: Node) -> Option<SymbolId> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("Identifier") && node.list("arguments").is_empty());
    match callee {
        Some(callee) => variable_of(scopes, callee),
        None => requested_callback(scopes, node),
    }
}

fn reschedules_itself(scopes: &Scopes, function: Node, variable: SymbolId) -> bool {
    let Some(body) = function.node("body").filter(|body| body.is("BlockStatement")) else {
        return false;
    };
    let reschedules = body.nodes("body").into_iter().any(|statement| {
        statement.is("ExpressionStatement")
            && statement
                .node("expression")
                .and_then(|expression| requested_callback(scopes, expression))
                == Some(variable)
    });
    reschedules && !own_nodes(body).iter().any(|node| EXITS.contains(&node.kind()))
}

fn endless_loop(scopes: &Scopes, effect: Node, variable: Option<SymbolId>) -> bool {
    let Some(variable) = variable else { return false };
    let definitions = scopes.defs(variable);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    const_function_of(definition)
        .is_some_and(|function| effect.contains(function) && reschedules_itself(scopes, function, variable))
}

/// `endlessFrameLoops`: the first start of each such loop in the effect's own body.
pub fn endless_frame_loops<'s>(scopes: &Scopes<'_, 's>, text: &str, effect: Node<'s>) -> Vec<Node<'s>> {
    if CANCEL.is_match(&text[effect.start() as usize..effect.end() as usize]) {
        return Vec::new();
    }
    let Some(body) = effect.node("body") else {
        return Vec::new();
    };
    let mut reported: Vec<Option<SymbolId>> = Vec::new();
    own_nodes(body)
        .into_iter()
        .filter(|node| {
            let started = started_function(scopes, *node);
            let is_new = !reported.contains(&started) && endless_loop(scopes, effect, started);
            reported.push(if is_new { started } else { None });
            is_new
        })
        .collect()
}
